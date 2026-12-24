<?php

declare(strict_types=1);

final class IntersectedTemplateCountable implements Countable
{
    public function count(): int
    {
        return 0;
    }
}

/**
 * @template T
 *
 * @param T&Countable $x
 * @param T $fallback
 *
 * @return T
 */
function intersected_template_pick(mixed $x, mixed $fallback): mixed
{
    return $fallback;
}

function intersected_template_scalar_argument(IntersectedTemplateCountable $c): IntersectedTemplateCountable
{
    // @mago-expect analysis:invalid-argument
    return intersected_template_pick(1, $c);
}

/**
 * @template T
 *
 * @param (T&Countable)|null $x
 * @param T $fallback
 *
 * @return T
 */
function intersected_template_pick_nullable(mixed $x, mixed $fallback): mixed
{
    return $fallback;
}

function intersected_template_null_argument(): string
{
    return intersected_template_pick_nullable(null, 'ok');
}
