#pragma once
#include <glib.h>

typedef enum {
    FEEDBACK_RIGHT,
    FEEDBACK_LEFT,
    FEEDBACK_ABOVE,
    FEEDBACK_BELOW
} FeedbackPosition;

typedef struct {
    gboolean dark;
    int scale;
    FeedbackPosition position;
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
void feedback_stop(void);
