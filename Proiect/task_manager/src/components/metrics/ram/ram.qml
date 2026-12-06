import QtQuick
import QtQuick.Layouts
import "../.."

ColumnLayout {
    id: root
    property var resourceData: ({})
    readonly property var stats: resourceData.details || ({})
    readonly property real hPad: Math.max(16, Math.min(32, root.width * 0.024))
    readonly property real vPad: Math.max(12, Math.min(22, root.height * 0.024))

    spacing: Math.max(10, Math.min(16, root.height * 0.018))

    Rectangle {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: 190
        color: Theme.cardSurface
        border.color: Theme.cardBorder
        border.width: 1
        radius: 16
        clip: true

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: root.hPad
            anchors.rightMargin: root.hPad
            anchors.topMargin: root.vPad
            anchors.bottomMargin: root.vPad
            spacing: Math.max(8, Math.min(14, parent.height * 0.025))

            Column {
                spacing: 4
                Text {
                    text: root.resourceData.title || "RAM"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: parent.parent.height < 320 ? Theme.fsXl : Theme.fsXxl
                    color: Theme.lightText
                }
                Text {
                    text: root.resourceData.subtitle || "16 GB"
                    font.family: Theme.fontSans
                    font.pixelSize: Theme.fsBase
                    color: Theme.lightText
                    opacity: 0.72
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: Theme.dividerColor
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Utilization"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: Theme.fsBase
                    color: Theme.lightText
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: "Last 60 seconds"
                    font.family: Theme.fontSans
                    font.weight: Font.Medium
                    font.pixelSize: Theme.fsSmall
                    color: Theme.lightText
                    opacity: 0.72
                }
            }

            HistoryChart {
                Layout.fillWidth: true
                Layout.fillHeight: true
                values: root.resourceData.history || []
                maxValue: 100
                strokeColor: Theme.ramStroke
                fillColor: Theme.ramFill
            }
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: ramDetailsCol.implicitHeight + root.vPad * 2
        color: Theme.cardSurface
        border.color: Theme.cardBorder
        border.width: 1
        radius: 16
        clip: true

        ColumnLayout {
            id: ramDetailsCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.hPad
            anchors.topMargin: root.vPad
            spacing: Math.max(10, root.vPad * 0.8)

            Text {
                text: "Memory details"
                font.family: Theme.fontSans
                font.weight: Font.DemiBold
                font.pixelSize: Theme.fsXl
                color: Theme.lightText
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: Theme.dividerColor
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 5
                columnSpacing: 12
                MetricItem { Layout.fillWidth: true; label: "Utilization"; value: root.stats.inUse || "—" }
                MetricItem { Layout.fillWidth: true; label: "Available"; value: root.stats.available || "—" }
                MetricItem { Layout.fillWidth: true; label: "Cached"; value: root.stats.cached || "—" }
                MetricItem { Layout.fillWidth: true; label: "Speed"; value: root.stats.speed || "—"; valuePixelSize: Theme.fsXl }
                MetricItem { Layout.fillWidth: true; label: "Slots"; value: root.stats.slots || "—"; valuePixelSize: Theme.fsXl }
            }
        }
    }
}