#pragma once
#include <glib.h>

typedef struct { double r, g, b; } RGB;

typedef struct {
    RGB ink, ink_end, glow;
    gboolean dark;
    int scale;
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
void feedback_stop(void);
