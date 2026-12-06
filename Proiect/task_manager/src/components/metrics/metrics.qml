import QtQuick
import QtQuick.Layouts
import ".."

Item {
    id: root
    implicitWidth: Window.width; implicitHeight: 952

    property int selectedIndex: 0

    readonly property var resourcesModel: [
        {
            key: "cpu",
            sourceFile: "cpu/cpu.qml",
            title: "CPU",
            subtitle: "Intel® Core™ i7-12700K",
            primaryReading: "25.4%",
            secondaryReading: "4.28 GHz current",
            strokeColor: Theme.cpuStroke,
            fillColor: Theme.cpuFill,
            maxValue: 100,
            history: [20, 19, 17, 22, 21, 28, 25, 29, 19, 22, 19, 23, 24, 27, 27, 25, 34, 37, 50, 55, 57, 43, 40, 28, 27, 24, 25, 28, 29, 33, 32, 43, 46, 62, 71, 72, 58, 50, 36, 28, 23, 18, 23, 22, 27, 25, 30, 26, 32, 31, 40, 45, 44, 38, 32, 33, 26, 27, 20, 27, 25.4],
            details: {
                utilization: "25.4%",
                currentSpeed: "4.28 GHz",
                upTime: "02:18:44",
                processes: "186",
                threads: "2,841",
                baseSpeed: "3.60 GHz",
                sockets: "1",
                cores: "12",
                logicalProcessors: "20",
                virtualization: "Enabled",
                l3Cache: "25 MB",
                l1Cache: "1.0 MB",
                l2Cache: "12 MB"
            }
        },
        {
            key: "ram",
            sourceFile: "ram/ram.qml",
            title: "RAM",
            subtitle: "16 GB",
            primaryReading: "10.6 / 16.0 GB",
            secondaryReading: "66% in use",
            strokeColor: Theme.ramStroke,
            fillColor: Theme.ramFill,
            maxValue: 100,
            history: [52, 53, 53, 54, 55, 55, 56, 56, 58, 60, 62, 62, 63, 64, 65, 65, 66, 66, 66, 66],
            details: {
                inUse: "6.7 GB",
                available: "8.9 GB",
                cached: "5.5 GB",
                speed: "3000 MHz",
                slots: "2 of 4"
            }
        },
        {
            key: "disk_c",
            sourceFile: "disk/disk.qml",
            title: "Disk (C:)",
            subtitle: "NVMe SSD",
            primaryReading: "18% active time",
            secondaryReading: "NVMe SSD",
            strokeColor: Theme.diskStroke,
            fillColor: Theme.diskFill,
            maxValue: 100,
            history: [8, 12, 10, 42, 15, 11, 9, 34, 14, 16, 12, 19, 18],
            details: {
                activeTime: "18%",
                avgResponseTime: "0.8 ms",
                queueLength: "0.24",
                readSpeed: "42.6 MB/s",
                writeSpeed: "12.4 MB/s",
                capacity: "512 GB",
                formatted: "476 GB",
                type: "SSD",
                interfaceType: "PCIe NVMe",
                systemDisk: "Yes",
                pageFile: "Yes"
            }
        },
        {
            key: "disk_d",
            sourceFile: "disk/disk.qml",
            title: "Disk (D:)",
            subtitle: "SATA HDD",
            primaryReading: "4% active time",
            secondaryReading: "SATA HDD",
            strokeColor: Theme.diskStroke,
            fillColor: Theme.diskFill,
            maxValue: 100,
            history: [2, 3, 2, 14, 5, 3, 2, 4, 3, 6, 4, 5, 4],
            details: {
                activeTime: "4%",
                avgResponseTime: "3.2 ms",
                queueLength: "0.05",
                readSpeed: "8.1 MB/s",
                writeSpeed: "1.9 MB/s",
                capacity: "1.0 TB",
                formatted: "931 GB",
                type: "HDD",
                interfaceType: "SATA 6Gb/s",
                systemDisk: "No",
                pageFile: "No"
            }
        },
        {
            key: "network",
            sourceFile: "network/network.qml",
            title: "Network",
            subtitle: "Ethernet",
            primaryReading: "2.40 Mb/s",
            secondaryReading: "↓ 1.84  /  ↑ 0.56 Mb/s",
            strokeColor: Theme.networkStroke,
            fillColor: Theme.networkFill,
            maxValue: 5,
            history: [1.2, 1.8, 3.1, 2.2, 2.5, 2.0, 2.8, 1.9, 2.1, 2.4, 1.7, 2.0, 1.84],
            secondaryHistory: [0.3, 0.5, 0.7, 0.4, 0.6, 0.5, 0.8, 0.4, 0.5, 0.6, 0.4, 0.5, 0.56],
            details: {
                receive: "1.84 Mb/s",
                send: "0.56 Mb/s",
                totalThroughput: "2.40 Mb/s",
                linkSpeed: "1.0 Gb/s",
                linkStatus: "Connected",
                adapter: "Intel® Ethernet I225-V",
                interfaceName: "Ethernet",
                connectionType: "Wired",
                ipv4: "192.168.1.24",
                subnetMask: "255.255.255.0",
                gateway: "192.168.1.1"
            }
        }
    ]

    readonly property var currentResource: resourcesModel[selectedIndex]

    function selectNext() {
        selectedIndex = (selectedIndex + 1) % resourcesModel.length
    }

    function selectPrevious() {
        selectedIndex = (selectedIndex - 1 + resourcesModel.length) % resourcesModel.length
    }

    Component.onCompleted: root.forceActiveFocus()
    onVisibleChanged: if (visible) root.forceActiveFocus()

    Keys.onTabPressed: (event) => {
        selectNext()
        event.accepted = true
    }

    Keys.onBacktabPressed: (event) => {
        selectPrevious()
        event.accepted = true
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Math.max(12, Math.min(32, root.width * 0.018))
        anchors.rightMargin: anchors.leftMargin
        anchors.topMargin: Math.max(10, Math.min(16, root.height * 0.018))
        anchors.bottomMargin: anchors.topMargin
        spacing: Math.max(12, Math.min(24, root.width * 0.014))

        // Panoul stâng: Resource overview (se adaptează pe width și height)
        Rectangle {
            id: sidebarCard
            Layout.preferredWidth: Math.max(260, Math.min(416, root.width * 0.25))
            Layout.fillHeight: true
            color: Theme.cardSurface
            border.color: Theme.cardBorder
            border.width: 1
            radius: 16
            clip: true

            ColumnLayout {
                anchors.fill: parent
                anchors.leftMargin: Math.max(10, Math.min(16, sidebarCard.width * 0.04))
                anchors.rightMargin: anchors.leftMargin
                anchors.topMargin: Math.max(12, Math.min(22, sidebarCard.height * 0.024))
                anchors.bottomMargin: Math.max(10, Math.min(16, sidebarCard.height * 0.018))
                spacing: Math.max(8, Math.min(18, sidebarCard.height * 0.02))

                Text {
                    Layout.leftMargin: 8
                    text: "Resources"
                    font.family: Theme.fontSans
                    font.weight: Font.DemiBold
                    font.pixelSize: sidebarCard.height < 650 ? Math.max(18, Math.round(Theme.fsXl * (sidebarCard.height / 700))) : Theme.fsXl
                    color: Theme.lightText
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: Math.max(6, Math.min(12, sidebarCard.height * 0.013))

                    Repeater {
                        model: root.resourcesModel

                        delegate: Rectangle {
                            id: itemCard
                            required property var modelData
                            required property int index
                            readonly property bool isSelected: index === root.selectedIndex
                            readonly property bool isHovered: cardMouseArea.containsMouse
                            readonly property real scaleFactor: Math.min(1.0, itemCard.height / 115.0)

                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 12
                            color: isSelected
                                ? Theme.resourceItemSelectedBg
                                : (isHovered ? Qt.rgba(0.384, 0.180, 1.0, 0.035) : Theme.plotBackground)
                            border.color: isSelected
                                        ? Theme.resourceItemSelectedBorder
                                        : (isHovered ? Qt.rgba(0.384, 0.180, 1.0, 0.16) : Theme.resourceItemBorder)
                            border.width: 1

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.max(10, Math.min(16, itemCard.width * 0.042))
                                anchors.rightMargin: anchors.leftMargin
                                anchors.topMargin: Math.max(6, Math.min(14, itemCard.height * 0.1))
                                anchors.bottomMargin: anchors.topMargin
                                spacing: Math.max(10, Math.min(20, itemCard.width * 0.05))

                                // Mini-grafic sparkline care se micșorează odată cu cardul
                                HistoryChart {
                                    Layout.preferredWidth: Math.max(68, Math.min(128, itemCard.width * 0.34))
                                    Layout.preferredHeight: Math.max(32, Math.min(68, itemCard.height * 0.62))
                                    Layout.alignment: Qt.AlignVCenter
                                    compact: true
                                    values: itemCard.modelData.history
                                    maxValue: itemCard.modelData.maxValue
                                    strokeColor: itemCard.modelData.strokeColor
                                    fillColor: itemCard.modelData.fillColor
                                }

                                // Texte sumar resursă
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    Layout.alignment: Qt.AlignVCenter
                                    spacing: Math.max(2, Math.min(6, itemCard.height * 0.045))

                                    Text {
                                        Layout.fillWidth: true
                                        text: itemCard.modelData.title
                                        font.family: Theme.fontSans
                                        font.weight: Font.DemiBold
                                        font.pixelSize: Math.max(14, Math.round(Theme.fsBig * itemCard.scaleFactor))
                                        color: Theme.lightText
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: itemCard.modelData.primaryReading
                                        font.family: Theme.fontSans
                                        font.weight: Font.DemiBold
                                        font.pixelSize: Math.max(13, Math.round(Theme.fsBase * itemCard.scaleFactor))
                                        color: Theme.lightText
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: itemCard.modelData.secondaryReading
                                        font.family: Theme.fontSans
                                        font.weight: Font.Normal
                                        font.pixelSize: Math.max(11, Math.round(Theme.fsSmall * itemCard.scaleFactor))
                                        color: Theme.lightText
                                        opacity: 0.67
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            MouseArea {
                                id: cardMouseArea
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                hoverEnabled: true
                                onClicked: root.selectedIndex = index
                            }
                        }
                    }
                }
            }
        }

        // Panoul drept: Loader dinamic pentru modulul resursei selectate
        Loader {
            id: detailLoader
            Layout.fillWidth: true; Layout.fillHeight: true
            source: root.currentResource.sourceFile

            onLoaded: {
                if (item) item.resourceData = Qt.binding(function() { return root.currentResource; });
            }
        }
    }
}