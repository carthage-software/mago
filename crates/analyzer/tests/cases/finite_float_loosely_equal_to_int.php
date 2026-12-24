<?php

declare(strict_types=1);

/** @throws InvalidArgumentException */
function ratio(float $value): string
{
    if (!is_finite($value)) {
        throw new InvalidArgumentException('Not finite.');
    }

    if ($value == 0) {
        return sprintf('%.1f', $value);
    }

    return 'nonzero';
}

/** @return 1.0 */
function only_one(int $number): float
{
    $value = (float) $number;
    if ($value != 1) {
        return 1.0;
    }

    return $value;
}

/** @param finite-float $value */
function in_switch(float $value): string
{
    switch ($value) {
        case 2:
            return 'two';
        default:
            return 'other';
    }
}
