#pragma once
#include <glib.h>

typedef struct { double r, g, b; } RGB;
typedef struct {
    RGB surface, rim, ink;
    int scale;
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
void feedback_stop(void);
