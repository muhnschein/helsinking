// SPDX-License-Identifier: GPL-3.0-or-later
import QtFeedback 5.0

HapticsEffect {
    attackTime: 0
    fadeTime: 0

    function buzz(strength, millis) {
        stop()
        attackIntensity = strength
        intensity = strength
        fadeIntensity = strength
        duration = millis
        start()
    }
}
