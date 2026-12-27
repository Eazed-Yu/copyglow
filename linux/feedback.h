#pragma once
#include <glib.h>

typedef struct { double r, g, b; } RGB;

typedef enum {
    ANIM_SPRING = 0,
    ANIM_PULSE = 1,
    ANIM_LIFT = 2,
    ANIM_DUPE = 3,
    ANIM_COUNT = 4
} AnimationStyle;

typedef struct {
    RGB surface, rim, ink, accent;
    int scale;
    AnimationStyle animation;
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
void feedback_stop(void);
