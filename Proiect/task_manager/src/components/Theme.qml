pragma Singleton
import QtQuick

QtObject {
    readonly property bool isDark: Qt.styleHints.colorScheme === Qt.Dark


    readonly property color lightBackground: isDark ? "#1a1a1a" : "#f5f8ff"
    readonly property color lightText: isDark ? "#f5f8ff" : "#1a1a1a"
    readonly property color hoverAccent: "#622eff"

    readonly property color cardSurface: isDark ? Qt.rgba(0, 0, 0, 0.37) : Qt.rgba(1, 1, 1, 0.37)
    readonly property color cardBorder: Qt.rgba(0.102, 0.102, 0.102, 0.14)
    readonly property color plotBackground: isDark ? Qt.rgba(0.102, 0.102, 0.102, 0.55) : Qt.rgba(0.961, 0.973, 1.0, 0.55)
    readonly property color dividerColor: Qt.rgba(0.102, 0.102, 0.102, 0.10)

    readonly property color resourceItemBorder: Qt.rgba(0.102, 0.102, 0.102, 0.10)
    readonly property color resourceItemSelectedBg: Qt.rgba(0.384, 0.180, 1.0, 0.06)
    readonly property color resourceItemSelectedBorder: Qt.rgba(0.384, 0.180, 1.0, 0.24)

    readonly property color cpuStroke: "#0e7490"
    readonly property color cpuFill: Qt.rgba(0.055, 0.455, 0.565, 0.16)
    readonly property color ramStroke: "#0d9488"
    readonly property color ramFill: Qt.rgba(0.051, 0.580, 0.533, 0.16)
    readonly property color diskStroke: "#16a34a"
    readonly property color diskFill: Qt.rgba(0.086, 0.639, 0.290, 0.16)
    readonly property color networkStroke: "#65a30d"
    readonly property color networkFill: Qt.rgba(0.396, 0.639, 0.051, 0.16)
    readonly property color networkSecondaryStroke: "#4d7c0f"

    readonly property string fontSans: "Inter"
    readonly property string fontMono: "Roboto Mono"
    readonly property int fsSmall: 16
    readonly property int fsBase: 19
    readonly property int fsBig: 22
    readonly property int fsXl: 27
    readonly property int fsXxl: 33
}