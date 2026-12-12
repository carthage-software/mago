<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T&Countable $value
 *
 * @return T&Countable
 */
function template_intersection_countable(mixed $value): mixed
{
    return $value;
}

function template_intersection_takes_countable(Countable $value): void {}

function template_intersection_with_scalar_argument(): void
{
    $first = template_intersection_countable(1); // @mago-expect analysis:invalid-argument
    template_intersection_takes_countable($first);

    $second = template_intersection_countable('text'); // @mago-expect analysis:invalid-argument
    template_intersection_takes_countable($second);
}
