<?php

declare(strict_types=1);

/**
 * @return non-empty-list<int<10, 12>>
 */
function pages(): array
{
    return range('10', '12');
}

/**
 * @return non-empty-list<finite-float>
 */
function halves(): array
{
    return range('1.5', '3.5');
}

/**
 * @return non-empty-list<non-empty-string>
 */
function letters(): array
{
    return range('a', 'e');
}
