<?php

declare(strict_types=1);

function describe(float $amount, int $count, string $name): string
{
    switch ($amount) {
        case null:
            return 'no amount';
    }

    switch ($count) {
        case null:
            return 'no count';
    }

    switch ($name) {
        case null:
            return 'no name';
    }

    return 'all set';
}

/**
 * @param positive-int $count
 */
function positive(int $count): string
{
    switch ($count) {
        // @mago-expect analysis:never-matching-switch-case
        case null:
            return 'never';
    }

    return 'some';
}
