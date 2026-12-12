<?php

declare(strict_types=1);

/**
 * @param list<string|int|float|bool|null> $pieces
 */
function implode_single_argument(array $pieces): string
{
    return implode($pieces) . join($pieces);
}
