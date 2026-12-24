<?php

declare(strict_types=1);

/**
 * @param 'INF'|'inf'|'1e999'|'x' $value
 *
 * @return '1e999'|'INF'
 */
function infinite(string $value): string
{
    if ($value == INF) {
        return $value;
    }

    return 'INF';
}

function any_text(string $value): string
{
    if ($value == INF) {
        return $value . ' is infinite';
    }

    return $value;
}
