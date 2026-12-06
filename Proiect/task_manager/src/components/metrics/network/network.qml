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
                    text: root.resourceData.title || "Network"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: parent.parent.height < 320 ? Theme.fsXl : Theme.fsXxl
                    color: Theme.lightText
                }
                Text {
                    text: root.resourceData.subtitle || "Ethernet"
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
                spacing: 16

                Text {
                    text: "Throughput (Mb/s)"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: Theme.fsBase
                    color: Theme.lightText
                }

                Item { Layout.fillWidth: true }

                Row {
                    spacing: 20

                    Row {
                        spacing: 8
                        Rectangle {
                            width: 28
                            height: 2.5
                            anchors.verticalCenter: parent.verticalCenter
                            color: Theme.networkStroke
                        }
                        Text {
                            text: "Receive"
                            font.family: Theme.fontSans
                            font.weight: Font.Medium
                            font.pixelSize: Theme.fsSmall
                            color: Theme.lightText
                            opacity: 0.72
                        }
                    }

                    Row {
                        spacing: 8
                        Row {
                            spacing: 4
                            anchors.verticalCenter: parent.verticalCenter
                            Repeater {
                                model: 4
                                Rectangle { width: 5; height: 2.5; color: Theme.networkSecondaryStroke }
                            }
                        }
                        Text {
                            text: "Send"
                            font.family: Theme.fontSans
                            font.weight: Font.Medium
                            font.pixelSize: Theme.fsSmall
                            color: Theme.lightText
                            opacity: 0.72
                        }
                    }
                }

                Item { Layout.preferredWidth: Math.max(8, Math.min(64, root.width * 0.04)) }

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
                secondaryValues: root.resourceData.secondaryHistory || []
                maxValue: root.resourceData.maxValue || 5
                yTickLabels: ["5", "4", "3", "2", "1", "0"]
                strokeColor: Theme.networkStroke
                fillColor: Theme.networkFill
            }
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: netDetailsCol.implicitHeight + root.vPad * 2
        color: Theme.cardSurface
        border.color: Theme.cardBorder
        border.width: 1
        radius: 16
        clip: true

        ColumnLayout {
            id: netDetailsCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.hPad
            anchors.topMargin: root.vPad
            spacing: Math.max(10, root.vPad * 0.8)

            Text {
                text: "Network details"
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
                        MetricItem { Layout.fillWidth: true; label: "Receive"; value: root.stats.receive || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Send"; value: root.stats.send || "—" }
                        MetricItem { Layout.fillWidth: true; label: "Total throughput"; value: root.stats.totalThroughput || "—" }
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
                        MetricItem { Layout.fillWidth: true; label: "Link speed"; value: root.stats.linkSpeed || "—"; valuePixelSize: Theme.fsXl }
                        MetricItem { Layout.fillWidth: true; label: "Link status"; value: root.stats.linkStatus || "—"; valuePixelSize: Theme.fsXl }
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

                    MetricItem { Layout.fillWidth: true; label: "Adapter"; value: root.stats.adapter || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Interface"; value: root.stats.interfaceName || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Connection type"; value: root.stats.connectionType || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }

                    MetricItem { Layout.fillWidth: true; label: "IPv4 address"; value: root.stats.ipv4 || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Subnet mask"; value: root.stats.subnetMask || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                    MetricItem { Layout.fillWidth: true; label: "Default gateway"; value: root.stats.gateway || "—"; valuePixelSize: Theme.fsBase; spacingBetween: 4 }
                }
            }
        }
    }
}