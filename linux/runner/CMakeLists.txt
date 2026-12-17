cmake_minimum_required(VERSION 3.13)
project(runner LANGUAGES CXX)

# Define the application target. To change its name, change BINARY_NAME in the
# top-level CMakeLists.txt, not the value here, or `flutter run` will no longer
# work.
#
# Any new source files that you add to the application should be added here.
add_executable(${BINARY_NAME}
  "main.cc"
  "my_application.cc"
  "${FLUTTER_MANAGED_DIR}/generated_plugin_registrant.cc"
)

# Apply the standard set of build settings. This can be removed for applications
# that need different build settings.
apply_standard_settings(${BINARY_NAME})

# Add preprocessor definitions for the application ID.
add_definitions(-DAPPLICATION_ID="${APPLICATION_ID}")

# Flutter 3.50.x's Linux engine statically links LLVM libunwind but exports its
# _Unwind_*/unw_* symbols into the global dynamic symbol table. The engine sits
# ahead of libgcc_s in DT_NEEDED, so those symbols interpose on libgcc's for
# every library loaded later -- including librlz.so, which dart:ffi dlopens.
# The engine exports _Unwind_GetIP but not _Unwind_Backtrace, so a Rust stack
# walk starts in libgcc and reads its context through LLVM's accessor, and the
# process takes a SIGSEGV. Link libgcc_s first so one unwinder serves everyone.
# Remove once Flutter stable includes flutter/flutter#196451.
target_link_options(${BINARY_NAME} PRIVATE "LINKER:--no-as-needed" "-lgcc_s" "LINKER:--as-needed")

# Add dependency libraries. Add any application-specific dependencies here.
target_link_libraries(${BINARY_NAME} PRIVATE flutter)
target_link_libraries(${BINARY_NAME} PRIVATE PkgConfig::GTK)

target_include_directories(${BINARY_NAME} PRIVATE "${CMAKE_SOURCE_DIR}")
