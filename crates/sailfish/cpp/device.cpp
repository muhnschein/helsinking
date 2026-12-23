// SPDX-License-Identifier: GPL-3.0-or-later
#include <QAccelerometer>
#include <QCoreApplication>
#include <QMutex>
#include <QMutexLocker>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QScopedPointer>
#include <QUrl>
#include <QVariant>
#include <cstdint>
#include <cstdio>

extern "C" void helsinking_device_tilt(void *samples, float x, float y, float z, std::uint64_t micros);

namespace {

const int SamplesPerSecond = 100;
QMutex lock;
QObject *device = nullptr;
QAccelerometer *accelerometer = nullptr;

}

extern "C" void helsinking_device_run(const char *qml, void *samples)
{
    static int argc = 1;
    static char name[] = "harbour-helsinking";
    static char *argv[] = { name, nullptr };
    QCoreApplication app(argc, argv);
    QAccelerometer sensor;
    sensor.setAccelerationMode(QAccelerometer::Combined);
    sensor.setDataRate(SamplesPerSecond);
    sensor.setSkipDuplicates(false);
    QObject::connect(&sensor, &QSensor::readingChanged, [&]() {
        const QAccelerometerReading *reading = sensor.reading();
        helsinking_device_tilt(samples, float(reading->x()), float(reading->y()), float(reading->z()), reading->timestamp());
    });
    if (!sensor.connectToBackend())
        std::fprintf(stderr, "harbour-helsinking: no accelerometer\n");
    QQmlEngine engine;
    QQmlComponent component(&engine, QUrl::fromLocalFile(QString::fromUtf8(qml)));
    QScopedPointer<QObject> object(component.create());
    if (!object)
        std::fprintf(stderr, "harbour-helsinking: %s\n", qPrintable(component.errorString()));
    {
        QMutexLocker locker(&lock);
        device = object.data();
        accelerometer = &sensor;
    }
    app.exec();
    QMutexLocker locker(&lock);
    device = nullptr;
    accelerometer = nullptr;
}

extern "C" bool helsinking_device_active(bool active, bool awake)
{
    QMutexLocker locker(&lock);
    if (!accelerometer)
        return false;
    QMetaObject::invokeMethod(accelerometer, active ? "start" : "stop", Qt::QueuedConnection);
    if (device) {
        QObject *target = device;
        QMetaObject::invokeMethod(target, "setAwake", Qt::QueuedConnection, Q_ARG(QVariant, awake));
    }
    return true;
}

extern "C" void helsinking_device_buzz(float strength, int millis)
{
    QMutexLocker locker(&lock);
    if (device)
        QMetaObject::invokeMethod(device, "buzz", Qt::QueuedConnection,
                                  Q_ARG(QVariant, double(strength)), Q_ARG(QVariant, millis));
}
