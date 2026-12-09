<?php

declare(strict_types=1);

function sprintf_positional_and_star_formats(string $value, int $precision): bool
{
    return sprintf('%1$s', $value) === '' || sprintf('%.*s', $precision, 'abc') === '';
}

/**
 * @param non-empty-string $value
 *
 * @return non-empty-string
 */
function sprintf_positional_keeps_non_empty(string $value): string
{
    return sprintf('%1$s', $value);
}
