import QtQuick
import ".."
import QtQuick.Layouts

Item {
    id: root

    property var values: []
    property var secondaryValues: []
    property real maxValue: 100
    property color strokeColor: Theme.cpuStroke
    property color fillColor: Theme.cpuFill
    property color secondaryStrokeColor: Theme.networkSecondaryStroke
    property bool compact: false
    property var yTickLabels: ["100%", "80%", "60%", "40%", "20%", "0%"]

    onValuesChanged: canvas.requestPaint()
    onSecondaryValuesChanged: canvas.requestPaint()
    onStrokeColorChanged: canvas.requestPaint()

    RowLayout {
        anchors.fill: parent
        spacing: root.compact ? 0 : 12

        Item {
            visible: !root.compact
            Layout.preferredWidth: 39
            Layout.fillHeight: true

            Repeater {
                model: root.yTickLabels
                delegate: Text {
                    required property string modelData
                    required property int index
                    anchors.right: parent.right
                    y: (index / Math.max(1, root.yTickLabels.length - 1)) * (canvas.height - height)
                    text: modelData
                    font.family: Theme.fontMono
                    font.pixelSize: canvas.height < 180 ? 12 : Theme.fsSmall
                    color: Theme.lightText
                    opacity: 0.70
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: root.compact ? root.fillColor : Theme.plotBackground
                radius: root.compact ? 6 : 0
                clip: true

                Canvas {
                    id: canvas
                    anchors.fill: parent
                    onWidthChanged: requestPaint()
                    onHeightChanged: requestPaint()

                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);

                        // 1. Grid (doar în modul complet)
                        if (!root.compact) {
                            const hSteps = 10;
                            for (let i = 0; i <= hSteps; i++) {
                                const gy = Math.round((i / hSteps) * (height - 1)) + 0.5;
                                ctx.strokeStyle = (i % 2 === 0)
                                    ? "rgba(26, 26, 26, 0.12)"
                                    : "rgba(26, 26, 26, 0.045)";
                                ctx.lineWidth = 1;
                                ctx.beginPath();
                                ctx.moveTo(0, gy);
                                ctx.lineTo(width, gy);
                                ctx.stroke();
                            }

                            const vSteps = 12;
                            for (let j = 0; j <= vSteps; j++) {
                                const gx = Math.round((j / vSteps) * (width - 1)) + 0.5;
                                ctx.strokeStyle = (j % 3 === 0)
                                    ? "rgba(26, 26, 26, 0.11)"
                                    : "rgba(26, 26, 26, 0.05)";
                                ctx.lineWidth = 1;
                                ctx.beginPath();
                                ctx.moveTo(gx, 0);
                                ctx.lineTo(gx, height);
                                ctx.stroke();
                            }
                        }

                        if (!root.values || root.values.length < 2) return;

                        const count = root.values.length;
                        const stepX = width / (count - 1);
                        const clampY = (v) => {
                            const ratio = Math.max(0, Math.min(1, v / Math.max(0.001, root.maxValue)));
                            return height - (ratio * (height - 4)) - 2;
                        };

                        // 2. Aria umplută pentru seria principală
                        ctx.beginPath();
                        ctx.moveTo(0, height);
                        for (let k = 0; k < count; k++) {
                            ctx.lineTo(k * stepX, clampY(root.values[k]));
                        }
                        ctx.lineTo(width, height);
                        ctx.closePath();
                        ctx.fillStyle = root.fillColor;
                        ctx.fill();

                        // 3. Linia principală
                        ctx.beginPath();
                        for (let k = 0; k < count; k++) {
                            const px = k * stepX;
                            const py = clampY(root.values[k]);
                            if (k === 0) ctx.moveTo(px, py);
                            else ctx.lineTo(px, py);
                        }
                        ctx.strokeStyle = root.strokeColor;
                        ctx.lineWidth = root.compact ? 1.75 : 2.25;
                        ctx.lineJoin = "round";
                        ctx.stroke();

                        // 4. Seria secundară (ex. Send la Network)
                        if (root.secondaryValues && root.secondaryValues.length >= 2) {
                            ctx.save();
                            ctx.setLineDash([6, 4]);
                            ctx.beginPath();
                            for (let s = 0; s < root.secondaryValues.length; s++) {
                                const sx = s * (width / (root.secondaryValues.length - 1));
                                const sy = clampY(root.secondaryValues[s]);
                                if (s === 0) ctx.moveTo(sx, sy);
                                else ctx.lineTo(sx, sy);
                            }
                            ctx.strokeStyle = root.secondaryStrokeColor;
                            ctx.lineWidth = 2;
                            ctx.stroke();
                            ctx.restore();
                        }

                        // 5. Punct indicator pe ultima valoare
                        if (!root.compact && (!root.secondaryValues || root.secondaryValues.length === 0)) {
                            const lastX = width - 4;
                            const lastY = clampY(root.values[count - 1]);
                            ctx.beginPath();
                            ctx.arc(lastX, lastY, 5, 0, Math.PI * 2);
                            ctx.fillStyle = root.strokeColor;
                            ctx.fill();
                        }
                    }
                }
            }

            // Axa X de timp
            Item {
                visible: !root.compact
                Layout.fillWidth: true
                Layout.preferredHeight: 21

                readonly property var timeLabels: ["−60 s", "−45 s", "−30 s", "−15 s", "Now"]
                Repeater {
                    model: parent.timeLabels
                    delegate: Text {
                        required property string modelData
                        required property int index
                        x: index === 0 ? 0
                           : index === 4 ? parent.width - width
                           : (index / 4) * parent.width - width / 2
                        text: modelData
                        font.family: Theme.fontMono
                        font.pixelSize: Theme.fsSmall
                        color: Theme.lightText
                        opacity: 0.70
                    }
                }
            }
        }
    }
}