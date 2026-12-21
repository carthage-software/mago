<?php

declare(strict_types=1);

/**
 * @param non-empty-list<int> $_values
 */
function range_rejects_invalid_step_take(array $_values): void
{
}

function range_rejects_zero_step(): void
{
    // @mago-expect analysis:impossible-assignment
    $values = range(1, 10, 0);
    // @mago-expect analysis:unevaluated-code
    range_rejects_invalid_step_take($values);
}

function range_rejects_negative_step_on_increasing_range(): void
{
    // @mago-expect analysis:impossible-assignment
    $values = range(1, 10, -1);
    // @mago-expect analysis:unevaluated-code
    range_rejects_invalid_step_take($values);
}

function range_rejects_step_wider_than_range(): void
{
    // @mago-expect analysis:impossible-assignment
    $values = range(5, 6, 3);
    // @mago-expect analysis:unevaluated-code
    range_rejects_invalid_step_take($values);
}

function range_accepts_valid_steps(): void
{
    range_rejects_invalid_step_take(range(10, 1, -1));
    range_rejects_invalid_step_take(range(5, 5, 3));
    range_rejects_invalid_step_take(range(1, 10, 9));
}
