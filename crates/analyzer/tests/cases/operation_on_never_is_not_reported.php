<?php

declare(strict_types=1);

final class Circle
{
    public const int SIDES = 0;
    public int $size = 1;
}

final class Square
{
    public const int SIDES = 4;
    public int $size = 1;
}

/** @throws LogicException */
function class_name_after_every_check(Circle|Square $shape): string
{
    if ($shape instanceof Circle) {
        return 'circle';
    }

    // @mago-expect analysis:redundant-condition
    if ($shape instanceof Square) {
        return 'square';
    }

    // @mago-expect analysis:no-value
    throw new LogicException('Unexpected shape ' . $shape::class);
}

function property_after_every_check(Circle|Square $shape): void
{
    if ($shape instanceof Circle) {
        return;
    }

    // @mago-expect analysis:redundant-condition
    if ($shape instanceof Square) {
        return;
    }

    // @mago-expect analysis:no-value
    echo $shape->size;
    // @mago-expect analysis:no-value
    echo $shape::SIDES;
}

function copy_after_every_check(Circle|Square $shape): object
{
    if ($shape instanceof Circle) {
        return $shape;
    }

    // @mago-expect analysis:redundant-condition
    if ($shape instanceof Square) {
        return $shape;
    }

    // @mago-expect analysis:never-return
    return clone $shape;
}

/**
 * @param Closure|string $name
 *
 * @return list<int>
 */
function call_and_spread_after_every_check(Closure|string $name): array
{
    if (is_string($name)) {
        return [];
    }

    // @mago-expect analysis:redundant-condition-given-docblock-type
    if ($name instanceof Closure) {
        return [];
    }

    $name();
    echo get_debug_type($name(...));

    return [...$name];
}
