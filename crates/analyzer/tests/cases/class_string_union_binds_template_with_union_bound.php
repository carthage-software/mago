<?php

declare(strict_types=1);

interface Shape {}

final class Circle implements Shape
{
    public function radius(): int
    {
        return 1;
    }
}

final class Label
{
    public function text(): string
    {
        return '';
    }
}

/**
 * @template T of Shape|Label
 *
 * @param class-string<T> $class
 *
 * @return T
 */
function build(string $class): object
{
    /** @var T */
    return new Circle();
}

/** @param class-string<Circle>|class-string<Label> $class */
function use_built(string $class): int|string
{
    $built = build($class);

    return $built instanceof Circle ? $built->radius() : $built->text();
}
