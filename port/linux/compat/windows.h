/* The hand-written overrides in port/src include <windows.h>; on Linux the toolkit's Win32 shim stands in for it. */
#pragma once
#include "platform/win32_compat.h"
#ifndef VK_F6
#define VK_F6 0x75
#endif
#ifndef VK_F8
#define VK_F8 0x77
#endif
