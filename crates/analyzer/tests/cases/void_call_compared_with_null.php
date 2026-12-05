<?php

declare(strict_types=1);

function nothing(): void
{
}

function via_is_null(): void
{
    if (is_null(nothing())) {
        echo 'always';
    }
}

function via_identity(): void
{
    if (nothing() === null) {
        echo 'always';
    }

    if (null === nothing()) {
        echo 'always';
    }
}
