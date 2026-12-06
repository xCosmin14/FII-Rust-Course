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

    // Card 1: CPU performance history (se micșorează dinamic)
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
                    text: root.resourceData.title || "CPU"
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
                strokeColor: Theme.cpuStroke
                fillColor: Theme.cpuFill
            }
        }
    }

    // Card 2: CPU details (responsive pe lățime)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: cpuDetailsCol.implicitHeight + root.vPad * 2
        color: Theme.cardSurface
        border.color: Theme.cardBorder
        border.width: 1
        radius: 16
        clip: true

        ColumnLayout {
            id: cpuDetailsCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.hPad
            anchors.topMargin: root.vPad
            spacing: Math.max(10, root.vPad * 0.8)

            Text {
                text: "CPU details"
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

                // Activitate procesor (stânga)
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 46
                    Layout.alignment: Qt.AlignTop
                    spacing: Math.max(10, root.vPad * 0.7)

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 3
                        columnSpacing: 12
                        MetricItem { Layout.fillWidth: true; label: "Utilization"; value: root.stats.utilization || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Current speed"; value: root.stats.currentSpeed || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Up time"; value: root.stats.upTime || "—" }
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
                        MetricItem { Layout.fillWidth: true; label: "Processes"; value: root.stats.processes || "—"; valuePixelSize: Theme.fsXl }
                        MetricItem { Layout.fillWidth: true; label: "Threads"; value: root.stats.threads || "—"; valuePixelSize: Theme.fsXl }
                        Item { Layout.fillWidth: true }
                    }
                }

                // Divider vertical
                Rectangle {
                    width: 1
                    Layout.fillHeight: true
                    color: Theme.dividerColor
                }

                // Specificații hardware (dreapta)
                GridLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 54
                    Layout.alignment: Qt.AlignTop
                    columns: 3
                    columnSpacing: 12
                    rowSpacing: Math.max(10, root.vPad * 0.75)

                    MetricItem { Layout.fillWidth: true; label: "Base speed"; value: root.stats.baseSpeed || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Sockets"; value: root.stats.sockets || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Cores"; value: root.stats.cores || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }

                    MetricItem { Layout.fillWidth: true; label: "Logical processors"; value: root.stats.logicalProcessors || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Virtualization"; value: root.stats.virtualization || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "L3 cache"; value: root.stats.l3Cache || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }

                    MetricItem { Layout.fillWidth: true; label: "L1 cache"; value: root.stats.l1Cache || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "L2 cache"; value: root.stats.l2Cache || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    Item { Layout.fillWidth: true }
                }
            }
        }
    }
}