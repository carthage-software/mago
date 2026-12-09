<?php

declare(strict_types=1);

/**
 * @return non-empty-list<finite-float>
 */
function quarters(): array
{
    return range(0, 1, 0.25);
}

/**
 * @return non-empty-list<int<1, 5>>
 */
function integral_step(): array
{
    return range(1, 5, 1.0);
}

/**
 * @return non-empty-list<finite-float|int<1, 2>>
 */
function any_step(float $step): array
{
    return range(1, 2, $step);
}

/**
 * @return non-empty-list<finite-float>
 */
function float_bounds(): array
{
    return range(0.5, 2.5);
}
