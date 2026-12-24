<?php

declare(strict_types=1);

function width(Imagick $image): int
{
    return $image->getImageGeometry()['width'];
}

function horizontal_resolution(Imagick $image): float
{
    return $image->getImageResolution()['x'];
}

/** @return list<string> */
function formats(): array
{
    return Imagick::queryFormats();
}

function difference(Imagick $image, Imagick $reference): float
{
    [$compared, $distortion] = $image->compareImages($reference, Imagick::METRIC_MEANSQUAREERROR);
    $compared->clear();

    return $distortion;
}

function version(): string
{
    return Imagick::getVersion()['versionString'];
}
