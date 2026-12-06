import QtQuick
import ".."
import QtQuick.Layouts

ColumnLayout {
    id: root
    property string label: ""
    property string value: ""
    property int valuePixelSize: Theme.fsXxl
    property int spacingBetween: 7

    readonly property real widthScale: root.width > 0 && root.width < 155
                                       ? Math.max(0.68, root.width / 165.0)
                                       : 1.0

    spacing: Math.max(3, Math.round(spacingBetween * widthScale))

    Text {
        Layout.fillWidth: true
        text: root.label
        font.family: Theme.fontSans
        font.weight: Font.Medium
        font.pixelSize: Math.max(12, Math.round(Theme.fsSmall * root.widthScale))
        color: Theme.lightText
        opacity: 0.70
        elide: Text.ElideRight
    }

    Text {
        Layout.fillWidth: true
        text: root.value
        font.family: Theme.fontSans
        font.weight: Font.DemiBold
        font.pixelSize: Math.max(15, Math.round(root.valuePixelSize * root.widthScale))
        color: Theme.lightText
        elide: Text.ElideRight
    }
}