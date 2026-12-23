// SPDX-License-Identifier: GPL-3.0-or-later
import QtQml 2.2
import QtFeedback 5.0

QtObject {
    property ThemeEffect weak: ThemeEffect { effect: ThemeEffect.PressWeak }
    property ThemeEffect normal: ThemeEffect { effect: ThemeEffect.Press }
    property ThemeEffect strong: ThemeEffect { effect: ThemeEffect.PressStrong }

    function buzz(strength) {
        var effect = strength < 0.35 ? weak : strength < 0.7 ? normal : strong
        if (effect.supported)
            effect.play()
    }
}
