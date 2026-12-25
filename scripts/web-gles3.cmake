# For the web raylib picks OpenGL ES 2 unless told otherwise. The game's shaders need ES 3, which is WebGL 2.
set(GRAPHICS GRAPHICS_API_OPENGL_ES3 CACHE STRING "")
include("$ENV{EMSDK}/upstream/emscripten/cmake/Modules/Platform/Emscripten.cmake")
