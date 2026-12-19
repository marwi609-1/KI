cmake_minimum_required(VERSION 3.20)
project(ostrakon CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()
set(CMAKE_CXX_FLAGS_RELEASE "-O3 -march=native -ffast-math -fno-finite-math-only")

find_program(GLSLANG glslangValidator REQUIRED)
set(SPV ${CMAKE_BINARY_DIR}/render.spv)
add_custom_command(
  OUTPUT ${SPV}
  COMMAND ${GLSLANG} -V --target-env vulkan1.2 -o ${SPV} ${CMAKE_SOURCE_DIR}/shaders/render.comp
  DEPENDS ${CMAKE_SOURCE_DIR}/shaders/render.comp ${CMAKE_SOURCE_DIR}/shaders/kernel.glsl ${CMAKE_SOURCE_DIR}/shaders/params.inc
  COMMENT "Compiling compute shader")
add_custom_target(shaders ALL DEPENDS ${SPV})

add_executable(ksr src/main.cpp)
add_dependencies(ksr shaders)
target_compile_definitions(ksr PRIVATE KSR_SPV_PATH="${SPV}")
set_source_files_properties(src/main.cpp PROPERTIES OBJECT_DEPENDS "${CMAKE_SOURCE_DIR}/shaders/kernel.glsl;${CMAKE_SOURCE_DIR}/shaders/params.inc")
target_link_libraries(ksr PRIVATE vulkan pthread)
