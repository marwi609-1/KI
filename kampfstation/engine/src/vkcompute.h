// Minimal Vulkan compute backend: one storage buffer (RGBA32F + depth in w),
// one uniform buffer with Params, frame dispatched in horizontal strips so a
// single submission never runs long enough to trip the GPU watchdog.
#pragma once
#include <vulkan/vulkan.h>

#include <algorithm>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <stdexcept>
#include <string>
#include <vector>

#define VKC(x)                                                                          \
    do {                                                                                \
        VkResult r_ = (x);                                                              \
        if (r_ != VK_SUCCESS) throw std::runtime_error(std::string("Vulkan error ") +   \
                                                       std::to_string(r_) + " at " #x); \
    } while (0)

class VkCompute {
public:
    std::string deviceName;

    void init(const std::string& spvPath, size_t maxPixels, size_t uboSize) {
        VkApplicationInfo app{VK_STRUCTURE_TYPE_APPLICATION_INFO};
        app.pApplicationName = "ostrakon";
        app.apiVersion = VK_API_VERSION_1_2;
        VkInstanceCreateInfo ici{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
        ici.pApplicationInfo = &app;
        VKC(vkCreateInstance(&ici, nullptr, &inst));
        uint32_t n = 0;
        VKC(vkEnumeratePhysicalDevices(inst, &n, nullptr));
        if (n == 0) throw std::runtime_error("no Vulkan device");
        std::vector<VkPhysicalDevice> devs(n);
        VKC(vkEnumeratePhysicalDevices(inst, &n, devs.data()));
        phys = devs[0];
        for (auto d : devs) {
            VkPhysicalDeviceProperties p;
            vkGetPhysicalDeviceProperties(d, &p);
            if (p.deviceType == VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU || p.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU) { phys = d; break; }
        }
        VkPhysicalDeviceProperties props;
        vkGetPhysicalDeviceProperties(phys, &props);
        deviceName = props.deviceName;
        uint32_t qn = 0;
        vkGetPhysicalDeviceQueueFamilyProperties(phys, &qn, nullptr);
        std::vector<VkQueueFamilyProperties> qf(qn);
        vkGetPhysicalDeviceQueueFamilyProperties(phys, &qn, qf.data());
        qfam = UINT32_MAX;
        for (uint32_t i = 0; i < qn; i++)
            if (qf[i].queueFlags & VK_QUEUE_COMPUTE_BIT) { qfam = i; break; }
        if (qfam == UINT32_MAX) throw std::runtime_error("no compute queue");
        float prio = 1.0f;
        VkDeviceQueueCreateInfo qci{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO};
        qci.queueFamilyIndex = qfam; qci.queueCount = 1; qci.pQueuePriorities = &prio;
        VkDeviceCreateInfo dci{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO};
        dci.queueCreateInfoCount = 1; dci.pQueueCreateInfos = &qci;
        VKC(vkCreateDevice(phys, &dci, nullptr, &dev));
        vkGetDeviceQueue(dev, qfam, 0, &queue);

        outSize = maxPixels * 16;
        makeBuffer(outSize, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT, outBuf, outMem, outPtr);
        uboSz = uboSize;
        makeBuffer(uboSz, VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT, uboBuf, uboMem, uboPtr);

        VkDescriptorSetLayoutBinding b[2]{};
        b[0].binding = 0; b[0].descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER; b[0].descriptorCount = 1; b[0].stageFlags = VK_SHADER_STAGE_COMPUTE_BIT;
        b[1].binding = 1; b[1].descriptorType = VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER; b[1].descriptorCount = 1; b[1].stageFlags = VK_SHADER_STAGE_COMPUTE_BIT;
        VkDescriptorSetLayoutCreateInfo dl{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
        dl.bindingCount = 2; dl.pBindings = b;
        VKC(vkCreateDescriptorSetLayout(dev, &dl, nullptr, &dsl));
        VkPipelineLayoutCreateInfo pl{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
        pl.setLayoutCount = 1; pl.pSetLayouts = &dsl;
        VKC(vkCreatePipelineLayout(dev, &pl, nullptr, &plo));

        std::ifstream f(spvPath, std::ios::binary);
        if (!f) throw std::runtime_error("cannot open " + spvPath);
        std::vector<char> code((std::istreambuf_iterator<char>(f)), {});
        VkShaderModuleCreateInfo sm{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
        sm.codeSize = code.size(); sm.pCode = reinterpret_cast<const uint32_t*>(code.data());
        VkShaderModule mod;
        VKC(vkCreateShaderModule(dev, &sm, nullptr, &mod));
        VkComputePipelineCreateInfo cp{VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO};
        cp.stage.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO;
        cp.stage.stage = VK_SHADER_STAGE_COMPUTE_BIT; cp.stage.module = mod; cp.stage.pName = "main";
        cp.layout = plo;
        VKC(vkCreateComputePipelines(dev, VK_NULL_HANDLE, 1, &cp, nullptr, &pipe));
        vkDestroyShaderModule(dev, mod, nullptr);

        VkDescriptorPoolSize ps[2] = {{VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1}, {VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 1}};
        VkDescriptorPoolCreateInfo dp{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO};
        dp.maxSets = 1; dp.poolSizeCount = 2; dp.pPoolSizes = ps;
        VKC(vkCreateDescriptorPool(dev, &dp, nullptr, &pool));
        VkDescriptorSetAllocateInfo da{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO};
        da.descriptorPool = pool; da.descriptorSetCount = 1; da.pSetLayouts = &dsl;
        VKC(vkAllocateDescriptorSets(dev, &da, &dset));
        VkDescriptorBufferInfo bi0{outBuf, 0, VK_WHOLE_SIZE}, bi1{uboBuf, 0, VK_WHOLE_SIZE};
        VkWriteDescriptorSet w[2]{};
        w[0].sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET; w[0].dstSet = dset; w[0].dstBinding = 0;
        w[0].descriptorCount = 1; w[0].descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER; w[0].pBufferInfo = &bi0;
        w[1] = w[0]; w[1].dstBinding = 1; w[1].descriptorType = VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER; w[1].pBufferInfo = &bi1;
        vkUpdateDescriptorSets(dev, 2, w, 0, nullptr);

        VkCommandPoolCreateInfo cpi{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
        cpi.queueFamilyIndex = qfam; cpi.flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT;
        VKC(vkCreateCommandPool(dev, &cpi, nullptr, &cmdPool));
        VkCommandBufferAllocateInfo cba{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
        cba.commandPool = cmdPool; cba.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY; cba.commandBufferCount = 1;
        VKC(vkAllocateCommandBuffers(dev, &cba, &cmd));
        VkFenceCreateInfo fci{VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
        VKC(vkCreateFence(dev, &fci, nullptr, &fence));
    }

    // params: pointer to the Params struct; tileOffsetSlot: float inside it that
    // receives the strip's first row. Output: w*h vec4.
    void render(void* params, float* tileOffsetSlot, int w, int h, int stripRows, float* out) {
        for (int y0 = 0; y0 < h; y0 += stripRows) {
            int rows = std::min(stripRows, h - y0);
            *tileOffsetSlot = float(y0);
            std::memcpy(uboPtr, params, uboSz);
            VkCommandBufferBeginInfo bi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
            bi.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
            VKC(vkResetCommandBuffer(cmd, 0));
            VKC(vkBeginCommandBuffer(cmd, &bi));
            vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, pipe);
            vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, plo, 0, 1, &dset, 0, nullptr);
            vkCmdDispatch(cmd, (w + 7) / 8, (rows + 7) / 8, 1);
            VkMemoryBarrier mb{VK_STRUCTURE_TYPE_MEMORY_BARRIER};
            mb.srcAccessMask = VK_ACCESS_SHADER_WRITE_BIT; mb.dstAccessMask = VK_ACCESS_HOST_READ_BIT;
            vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT, VK_PIPELINE_STAGE_HOST_BIT, 0, 1, &mb, 0, nullptr, 0, nullptr);
            VKC(vkEndCommandBuffer(cmd));
            VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO};
            si.commandBufferCount = 1; si.pCommandBuffers = &cmd;
            VKC(vkResetFences(dev, 1, &fence));
            VKC(vkQueueSubmit(queue, 1, &si, fence));
            VKC(vkWaitForFences(dev, 1, &fence, VK_TRUE, UINT64_MAX));
        }
        if (!coherent) {
            VkMappedMemoryRange r{VK_STRUCTURE_TYPE_MAPPED_MEMORY_RANGE};
            r.memory = outMem; r.size = VK_WHOLE_SIZE;
            VKC(vkInvalidateMappedMemoryRanges(dev, 1, &r));
        }
        std::memcpy(out, outPtr, size_t(w) * h * 16);
    }

    ~VkCompute() {
        if (dev) {
            vkDeviceWaitIdle(dev);
            vkDestroyFence(dev, fence, nullptr);
            vkDestroyCommandPool(dev, cmdPool, nullptr);
            vkDestroyDescriptorPool(dev, pool, nullptr);
            vkDestroyPipeline(dev, pipe, nullptr);
            vkDestroyPipelineLayout(dev, plo, nullptr);
            vkDestroyDescriptorSetLayout(dev, dsl, nullptr);
            vkDestroyBuffer(dev, outBuf, nullptr); vkFreeMemory(dev, outMem, nullptr);
            vkDestroyBuffer(dev, uboBuf, nullptr); vkFreeMemory(dev, uboMem, nullptr);
            vkDestroyDevice(dev, nullptr);
        }
        if (inst) vkDestroyInstance(inst, nullptr);
    }

private:
    VkInstance inst = VK_NULL_HANDLE;
    VkPhysicalDevice phys = VK_NULL_HANDLE;
    VkDevice dev = VK_NULL_HANDLE;
    VkQueue queue = VK_NULL_HANDLE;
    uint32_t qfam = 0;
    VkBuffer outBuf{}, uboBuf{};
    VkDeviceMemory outMem{}, uboMem{};
    void* outPtr = nullptr;
    void* uboPtr = nullptr;
    size_t outSize = 0, uboSz = 0;
    bool coherent = true;
    VkDescriptorSetLayout dsl{};
    VkPipelineLayout plo{};
    VkPipeline pipe{};
    VkDescriptorPool pool{};
    VkDescriptorSet dset{};
    VkCommandPool cmdPool{};
    VkCommandBuffer cmd{};
    VkFence fence{};

    void makeBuffer(size_t size, VkBufferUsageFlags usage, VkBuffer& buf, VkDeviceMemory& mem, void*& ptr) {
        VkBufferCreateInfo bc{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
        bc.size = size; bc.usage = usage; bc.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
        VKC(vkCreateBuffer(dev, &bc, nullptr, &buf));
        VkMemoryRequirements req;
        vkGetBufferMemoryRequirements(dev, buf, &req);
        VkPhysicalDeviceMemoryProperties mp;
        vkGetPhysicalDeviceMemoryProperties(phys, &mp);
        // prefer device-local + host-visible + coherent (unified memory on an APU), then cached host memory
        int best = -1, bestScore = -1;
        for (uint32_t i = 0; i < mp.memoryTypeCount; i++) {
            if (!(req.memoryTypeBits & (1u << i))) continue;
            auto fl = mp.memoryTypes[i].propertyFlags;
            if (!(fl & VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT)) continue;
            int score = 0;
            if (fl & VK_MEMORY_PROPERTY_HOST_COHERENT_BIT) score += 4;
            if (fl & VK_MEMORY_PROPERTY_HOST_CACHED_BIT) score += 2;
            if (fl & VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT) score += 1;
            if (score > bestScore) { bestScore = score; best = int(i); }
        }
        if (best < 0) throw std::runtime_error("no host-visible memory type");
        if (!(mp.memoryTypes[best].propertyFlags & VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)) coherent = false;
        VkMemoryAllocateInfo ma{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
        ma.allocationSize = req.size; ma.memoryTypeIndex = uint32_t(best);
        VKC(vkAllocateMemory(dev, &ma, nullptr, &mem));
        VKC(vkBindBufferMemory(dev, buf, mem, 0));
        VKC(vkMapMemory(dev, mem, 0, VK_WHOLE_SIZE, 0, &ptr));
    }
};
