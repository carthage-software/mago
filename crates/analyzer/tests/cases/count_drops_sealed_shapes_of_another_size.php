<?php

declare(strict_types=1);

/** @param array{short: string}|array{long: string, details: string} $a */
function count_sealed_shapes_exact(array $a): string
{
    if (count($a) === 2) {
        return $a['long'] . $a['details'];
    }

    return '';
}

/** @param array{short: string}|array{long: string, details?: string} $a */
function count_sealed_shapes_at_least(array $a): string
{
    if (count($a) >= 2) {
        return $a['long'];
    }

    return '';
}
