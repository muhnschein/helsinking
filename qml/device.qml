// SPDX-License-Identifier: GPL-3.0-or-later
import QtQml 2.2
import Nemo.KeepAlive 1.2

QtObject {
    id: device

    property bool awake: false

    property QtObject blanking: Binding {
        target: DisplayBlanking
        property: "preventBlanking"
        value: device.awake
    }

    property QtObject haptics: null

    Component.onCompleted: {
        var component = Qt.createComponent(Qt.resolvedUrl("haptics.qml"))
        haptics = component.createObject(device)
        if (!haptics)
            console.warn("no haptics:", component.errorString())
    }

    function setAwake(value) {
        awake = value
    }

    function buzz(strength, millis) {
        if (haptics)
            haptics.buzz(strength, millis)
    }
}
