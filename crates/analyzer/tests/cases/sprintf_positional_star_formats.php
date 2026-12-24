<?php

declare(strict_types=1);

function sprintf_positional_star_formats(string $value, int $width, int $precision): bool
{
    return sprintf('%1$*2$s', $value, $width) === '' || sprintf('%1$.*2$s', 'abc', $precision) === '';
}
