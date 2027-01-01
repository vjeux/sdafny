// pal_networking.c only wants to know that this field has two bytes. The headers for Macs that other systems can have do not include this file of Apple's.
#pragma once
struct xsocket { short so_linger; };
