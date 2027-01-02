<?php

declare(strict_types=1);

interface CaughtMarker {}

function caught_throwable(Throwable $error): void {}

function caught_marker(callable $work): void
{
    try {
        $work();
    } catch (CaughtMarker $error) {
        caught_throwable($error);
        echo $error->getMessage();
    }
}
