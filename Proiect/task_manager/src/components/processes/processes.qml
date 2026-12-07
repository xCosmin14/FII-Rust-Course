import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import task_manager

import "../../"

Item {
    id: root
    implicitWidth: Window.width + Theme.sp32
    implicitHeight: 984 

    property bool groupByType: true
    property int refreshIntervalMs: Processes.refresh_speed_ms()

    property var summaryMetrics: [
        { key: "cpu",     total: "25.4%", label: "CPU %",          color: Theme.cpuColor },
        { key: "ram",     total: "4,030", label: Window.width > 1460 ? "RAM (MB)" : "RAM", color: Theme.ramColor },
        { key: "network", total: "2.40",  label: Window.width > 1460 ? "Network (Mb/s)" : "Network", color: Theme.networkColor }
    ]

    // Semnale pentru acțiunile din meniul click-dreapta (conectabile la Rust)
    signal endTaskRequested(int pid)
    signal openFileLocationRequested(string executablePath)
    signal searchOnlineRequested(string appName)
    signal propertiesRequested(string executablePath)

    // Numărul total de rânduri vizibile (părinți + copii expandați)
    readonly property int visibleEntriesCount: {
        var total = 0
        for (var g = 0; g < processGroups.length; g++) {
            var procs = processGroups[g].processes

            for (var p = 0; p < procs.length; p++) {
                total += 1
                if (procs[p].expanded && procs[p].children) 
                    total += procs[p].children.length
            }
        }
        return total
    }

    // Listă grupată sau plată în funcție de checkbox-ul "Group by type"
    readonly property var effectiveGroups: {
        if (groupByType) return processGroups
        var flat = []
        for (var g = 0; g < processGroups.length; g++) {
            for (var p = 0; p < processGroups[g].processes.length; p++) 
                flat.push(processGroups[g].processes[p])
        }
        return [{ title: "", processes: flat }]
    }

    function toggleProcessExpanded(groupIdx, procIdx) {
        var copy = JSON.parse(JSON.stringify(processGroups))
        if (groupByType)
            copy[groupIdx].processes[procIdx].expanded = !copy[groupIdx].processes[procIdx].expanded
        else {
            var cursor = 0
            for (var g = 0; g < copy.length; g++) {
                for (var p = 0; p < copy[g].processes.length; p++) {
                    if (cursor === procIdx) {
                        copy[g].processes[p].expanded = !copy[g].processes[p].expanded
                        processGroups = copy
                        return
                    }
                    cursor++
                }
            }
        }
        processGroups = copy
    }

    function buildRowMetrics(proc) {
        return [
            { value: proc.cpu, ratio: proc.cpuRatio, color: Theme.cpuColor },
            { value: proc.ram, ratio: proc.ramRatio, color: Theme.ramColor },
            { value: proc.net, ratio: proc.netRatio, color: Theme.networkColor }
        ]
    }


    function applyProcessesJson(jsonStr) {
        if (!jsonStr) return

        root.processGroups = JSON.parse(jsonStr)
    }


    Timer {
        interval: root.refreshIntervalMs
        running: root.refreshIntervalMs > 0 && root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: root.applyProcessesJson(Processes.refresh_processes())
    }


    // Meniu click-dreapta pe proces
    property var contextProcess: null
    Menu {
        id: processContextMenu

        MenuItem {
            text: "End task"
            onTriggered: if (root.contextProcess) root.endTaskRequested(root.contextProcess.pid)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
            }
        }
        MenuSeparator {}
        MenuItem {
            text: "Open file location"
            onTriggered: if (root.contextProcess) root.openFileLocationRequested(root.contextProcess.path)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
            }
        }
        MenuItem {
            text: "Search online"
            onTriggered: if (root.contextProcess) root.searchOnlineRequested(root.contextProcess.appName)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
            }
        }
        MenuItem {
            text: "Properties"
            onTriggered: if (root.contextProcess) root.propertiesRequested(root.contextProcess.path)

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true 
            }
        }
    }

    // 2. CONȚINUTUL PAGINII PROCESSES (fără barele de sus din Main.qml)
    Rectangle {
        id: processMonitorCard
        anchors.fill: parent
        anchors.topMargin: Theme.sp4; anchors.leftMargin: Theme.sp8
        anchors.rightMargin: Theme.sp8; anchors.bottomMargin: 21
        radius: Theme.sp4
        color: Theme.surfaceBackground
        border.width: 1; border.color: Theme.cardBorder
        clip: true

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // A. Antetul tabelului 
            Rectangle {
                Layout.fillWidth: true; Layout.preferredHeight: 56
                color: Theme.tableHeaderBg

                RowLayout {
                    anchors.fill: parent
                    anchors.topMargin: -4
                    anchors.leftMargin: Theme.sp4; anchors.rightMargin: Theme.sp4
                    spacing: Theme.sp4

                    Item { Layout.preferredWidth: 40; Layout.fillHeight: true }
                    Item { Layout.preferredWidth: 24; Layout.fillHeight: true }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 142
                        text: "App name"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 255
                        text: "Path"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 143
                        text: "Process name"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Text {
                        Layout.fillWidth: true; Layout.preferredWidth: 158
                        text: "Description"
                        font.family: Theme.fontSans
                        font.pixelSize: Theme.fsBase
                        font.weight: Font.DemiBold
                        color: Theme.primaryText
                    }

                    Repeater {
                        model: root.summaryMetrics
                        delegate: Item {
                            required property var modelData
                            required property int index

                            Layout.fillWidth: true; Layout.preferredHeight: 60
                            Layout.preferredWidth: index === 0 ? 81 : (index === 1 ? 94 : 97)

                            Column {
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2

                                Text {
                                    anchors.right: parent.right
                                    text: modelData.total
                                    font.family: Theme.fontSans
                                    font.pixelSize: Theme.fsMetricTotal
                                    font.weight: Font.DemiBold
                                    color: Theme.primaryText
                                }

                                Row {
                                    anchors.right: parent.right
                                    spacing: 8

                                    Rectangle {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 6; height: 6
                                        radius: 3
                                        color: modelData.color
                                    }

                                    Text {
                                        text: modelData.label
                                        font.family: Theme.fontSans
                                        font.pixelSize: Theme.fsSmall
                                        font.weight: Font.Medium
                                        color: Theme.primaryText
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // B. Corpul tabelului
            Flickable {
                id: tableFlickable
                Layout.fillWidth: true; Layout.fillHeight: true
                contentWidth: width; contentHeight: tableColumn.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                }

                Column {
                    id: tableColumn
                    width: tableFlickable.width
                    spacing: 0

                    Repeater {
                        model: root.effectiveGroups
                        delegate: Column {
                            id: groupDelegate
                            required property var modelData
                            required property int index
                            readonly property int groupIndex: index

                            width: tableColumn.width
                            spacing: 0

                            // Header-ul grupului ("Apps 7" / "Background processes 7")
                            Rectangle {
                                visible: root.groupByType && groupDelegate.modelData.title !== ""
                                width: parent.width; height: 36
                                color: Theme.groupHeaderBg

                                Rectangle {
                                    anchors.top: parent.top
                                    width: parent.width; height: 1
                                    color: Theme.rowDivider
                                }

                                Row {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left; anchors.leftMargin: 24
                                    spacing: 12

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: groupDelegate.modelData.title
                                        font.family: Theme.fontSans
                                        font.pixelSize: Theme.fsSmall
                                        font.weight: Font.DemiBold
                                        color: Theme.primaryText
                                    }

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: groupDelegate.modelData.processes ? groupDelegate.modelData.processes.length : 0
                                        font.family: Theme.fontSans
                                        font.pixelSize: 14
                                        font.weight: Font.Normal
                                        color: Theme.primaryText
                                    }
                                }
                            }

                            // Rândurile proceselor din grup
                            Repeater {
                                model: groupDelegate.modelData.processes
                                delegate: Column {
                                    id: procBlock
                                    required property var modelData
                                    required property int index
                                    readonly property int procIndex: index
                                    readonly property bool hasChildren: Boolean(modelData.children && modelData.children.length > 0)

                                    width: groupDelegate.width
                                    spacing: 0

                                    ProcessRow {
                                        width: parent.width
                                        processItem: procBlock.modelData
                                        isChild: false
                                        hasChildren: procBlock.hasChildren
                                        isExpanded: Boolean(procBlock.modelData.expanded)
                                        rowIndex: procBlock.procIndex
                                        onToggleExpand: root.toggleProcessExpanded(groupDelegate.groupIndex, procBlock.procIndex)
                                        onRightClicked: (item) => {
                                            root.contextProcess = item
                                            processContextMenu.popup()
                                        }
                                    }

                                    Repeater {
                                        model: (procBlock.hasChildren && procBlock.modelData.expanded)
                                               ? procBlock.modelData.children : []
                                        delegate: ProcessRow {
                                            required property var modelData
                                            required property int index

                                            width: procBlock.width
                                            processItem: modelData
                                            isChild: true
                                            hasChildren: false
                                            isExpanded: false
                                            rowIndex: index
                                            onRightClicked: (item) => {
                                                root.contextProcess = item
                                                processContextMenu.popup()
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // C. Footer
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 48
                radius: Theme.sp4
                color: Theme.surfaceBackground

                Rectangle {
                    anchors.top: parent.top
                    width: parent.width; height: 1
                    color: Theme.rowDivider
                }

                Text {
                    anchors.left: parent.left; anchors.leftMargin: 24
                    anchors.top: parent.top; anchors.topMargin: Theme.sp4
                    text: root.visibleEntriesCount + " entries shown"
                    font.family: Theme.fontSans
                    font.pixelSize: Theme.fsSmall
                    font.weight: Font.Medium
                    color: Theme.primaryText
                }
            }
        }
    }


    // 3. COMPONENTE INTERNE REUTILIZABILE

    component ProcessRow: Rectangle {
        id: rowRoot
        property var processItem
        property bool isChild: false
        property bool hasChildren: false
        property bool isExpanded: false
        property bool hasBar: Window.width >= 1460
        property int rowIndex: 0

        signal toggleExpand()
        signal rightClicked(var item)

        height: 44
        color: {
            if (rowHover.containsMouse) return Theme.expandedRowBg
            if (isChild) return Theme.childRowBg
            if (hasChildren && isExpanded) return Theme.expandedRowBg
            return (rowIndex % 2 === 1) ? Theme.zebraRowBg : "transparent"
        }

        Rectangle {
            anchors.top: parent.top
            width: parent.width; height: 1
            color: Theme.rowDivider
        }

        MouseArea {
            id: rowHover
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: (mouse) => {
                if (mouse.button === Qt.RightButton) rowRoot.rightClicked(rowRoot.processItem)
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Theme.sp4; anchors.rightMargin: Theme.sp4
            spacing: Theme.sp4

            Item {
                Layout.preferredWidth: Theme.sp8; Layout.fillHeight: true

                Rectangle {
                    visible: !rowRoot.isChild && rowRoot.hasChildren
                    anchors.centerIn: parent
                    width: Theme.sp8; height: Theme.sp8
                    radius: Theme.sp2
                    color: rowRoot.isExpanded ? Theme.chevronExpandedBg : Theme.chevronCollapsedBg

                    Canvas {
                        anchors.centerIn: parent
                        width: 14; height: 14
                        opacity: Theme.levelRowChevron
                        rotation: rowRoot.isExpanded ? 0 : -90
                        Behavior on rotation { NumberAnimation { duration: 120 } }

                        onPaint: {
                            var ctx = getContext("2d")
                            ctx.clearRect(0, 0, width, height)
                            ctx.strokeStyle = Theme.primaryText
                            ctx.lineWidth = 1.8
                            ctx.lineCap = "round"
                            ctx.lineJoin = "round"
                            ctx.beginPath()
                            ctx.moveTo(2.5, 5)
                            ctx.lineTo(7, 9.5)
                            ctx.lineTo(11.5, 5)
                            ctx.stroke()
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: rowRoot.toggleExpand()
                    }
                }

                Item {
                    visible: rowRoot.isChild
                    anchors.fill: parent

                    Rectangle {
                        x: 19; y: 0
                        width: 1; height: parent.height
                        color: Theme.accentHover
                        opacity: Theme.levelTreeGuide
                    }
                    Rectangle {
                        x: 19; y: 21
                        width: 11; height: 1
                        color: Theme.accentHover
                        opacity: Theme.levelTreeGuide
                    }
                }
            }

            AppIconBadge {
                Layout.preferredWidth: 24; Layout.preferredHeight: 24
                opacity: rowRoot.isChild ? Theme.levelChildIcon : 1.0
                iconSource: rowRoot.processItem.iconSource
                iconKind: rowRoot.processItem.iconKind
                badgeColor: rowRoot.processItem.iconColor
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 142
                text: rowRoot.processItem.appName
                elide: Text.ElideRight
                font.family: Theme.fontSans
                font.pixelSize: Theme.fsSmall
                font.weight: rowRoot.isChild ? Font.Normal : Font.DemiBold
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 255
                text: rowRoot.processItem.path
                elide: Text.ElideMiddle
                opacity: Theme.levelPathText
                font.family: Theme.fontMono
                font.pixelSize: 14
                font.weight: Font.Normal
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 143
                text: rowRoot.processItem.processName
                elide: Text.ElideRight
                font.family: Theme.fontMono
                font.pixelSize: 14
                font.weight: Font.Normal
                color: Theme.primaryText
            }

            Text {
                Layout.fillWidth: true; Layout.preferredWidth: 158
                text: rowRoot.processItem.description
                elide: Text.ElideRight
                font.family: Theme.fontSans
                font.pixelSize: Theme.fsSmall
                font.weight: Font.Normal
                color: Theme.primaryText
            }

            Repeater {
                model: root.buildRowMetrics(rowRoot.processItem)

                delegate: Item {
                    required property var modelData
                    required property int index

                    Layout.fillWidth: true; Layout.preferredHeight: 30
                    Layout.preferredWidth: index === 0 ? 81 : (index === 1 ? 94 : 97)

                    Item {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: rowRoot.hasBar ? 134 : metricText.implicitWidth
                        height: 30

                        Rectangle {
                            visible: rowRoot.hasBar
                            x: 8; y: 13
                            width: 50; height: 4
                            radius: 2
                            color: modelData.color
                            opacity: Theme.levelMeterTrack
                        }

                        Rectangle {
                            visible: rowRoot.hasBar
                            x: 8; y: 13
                            height: 4
                            radius: 2
                            color: modelData.color
                            width: (modelData.ratio <= 0) ? 0
                                : Math.max(3, Math.min(50, Math.round(50 * modelData.ratio)))
                        }

                        Text {
                            id: metricText
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.value
                            font.family: Theme.fontMono
                            font.pixelSize: 15
                            font.weight: Font.Normal
                            color: Theme.primaryText
                        }
                    }
                }
            }
        
        }
    }

    component AppIconBadge: Rectangle {
        id: badge
        property string iconSource: ""
        property string iconKind: "service"
        property color badgeColor: "#394867"

        width: 24; height: 24
        radius: 5
        color: badgeColor
        clip: true

        Image {
            id: realIcon
            anchors.fill: parent
            source: badge.iconSource
            visible: status === Image.Ready
            fillMode: Image.PreserveAspectFit
            smooth: true
        }

        Text {
            visible: !realIcon.visible
            anchors.centerIn: parent
            color: "#ffffff"
            font.family: Theme.fontMono
            font.pixelSize: 11
            font.weight: Font.Bold

            text: {
                switch (badge.iconKind) {
                    case "browser":  return "🌐"
                    case "code":     return "<>"
                    case "folder":   return "📁"
                    case "terminal": return ">_"
                    case "music":    return "♪"
                    case "image":    return "▣"
                    case "network":  return "◈"
                    case "audio":    return "ılı"
                    default:         return "⚙"
                }
            }
        }
    }
}