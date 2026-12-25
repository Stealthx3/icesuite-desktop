# SPDX-License-Identifier: LGPL-2.1-or-later
# IceSuite Hello (Qt), from icesuite-release's samples/windows-qt (MIT): the smallest Qt 6 Widgets app, which
# adds itself to Steam through icesuite-desktop's C ABI.
cmake_minimum_required(VERSION 3.21)
project(IceSuiteHelloQt VERSION 0.1.0 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 REQUIRED COMPONENTS Widgets)
set(ISD_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." CACHE PATH "icesuite-desktop checkout")
set(ISD_LIB_DIR "${ISD_ROOT}/target/release" CACHE PATH "folder holding libicesuite_desktop.so")
qt_standard_project_setup()
qt_add_executable(IceSuiteHelloQt WIN32 main.cpp)
target_include_directories(IceSuiteHelloQt PRIVATE "${ISD_ROOT}/include")
target_link_directories(IceSuiteHelloQt PRIVATE "${ISD_LIB_DIR}")
target_link_libraries(IceSuiteHelloQt PRIVATE Qt6::Widgets icesuite_desktop)
target_compile_definitions(IceSuiteHelloQt PRIVATE APP_VERSION="${PROJECT_VERSION}")
