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
                    text: root.resourceData.title || "Disk (C:)"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: parent.parent.height < 320 ? Theme.fsXl : Theme.fsXxl
                    color: Theme.lightText
                }
                Text {
                    text: root.resourceData.subtitle || ""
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
                    text: "Active time"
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
                strokeColor: Theme.diskStroke
                fillColor: Theme.diskFill
            }
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: diskDetailsCol.implicitHeight + root.vPad * 2
        color: Theme.cardSurface
        border.color: Theme.cardBorder
        border.width: 1
        radius: 16
        clip: true

        ColumnLayout {
            id: diskDetailsCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.hPad
            anchors.topMargin: root.vPad
            spacing: Math.max(10, root.vPad * 0.8)

            Text {
                text: "Disk details"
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

            RowLayout {
                Layout.fillWidth: true
                spacing: Math.max(14, root.hPad)

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 46
                    Layout.alignment: Qt.AlignTop
                    spacing: Math.max(10, root.vPad * 0.7)

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 3
                        columnSpacing: 12
                        MetricItem { Layout.fillWidth: true; label: "Active time"; value: root.stats.activeTime || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Avg. response time"; value: root.stats.avgResponseTime || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Queue length"; value: root.stats.queueLength || "—" }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        height: 1
                        color: Theme.dividerColor
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 3
                        columnSpacing: 12
                        MetricItem { Layout.fillWidth: true; label: "Read speed"; value: root.stats.readSpeed || "—"; valuePixelSize: Theme.fsXl }
                        MetricItem { Layout.fillWidth: true; label: "Write speed"; value: root.stats.writeSpeed || "—"; valuePixelSize: Theme.fsXl }
                        Item { Layout.fillWidth: true }
                    }
                }

                Rectangle {
                    width: 1
                    Layout.fillHeight: true
                    color: Theme.dividerColor
                }

                GridLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 54
                    Layout.alignment: Qt.AlignTop
                    columns: 3
                    columnSpacing: 12
                    rowSpacing: Math.max(10, root.vPad * 0.75)

                    MetricItem { Layout.fillWidth: true; label: "Capacity"; value: root.stats.capacity || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Formatted"; value: root.stats.formatted || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Type"; value: root.stats.type || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }

                    MetricItem { Layout.fillWidth: true; label: "Interface"; value: root.stats.interfaceType || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "System disk"; value: root.stats.systemDisk || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Page file"; value: root.stats.pageFile || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                }
            }
        }
    }
}