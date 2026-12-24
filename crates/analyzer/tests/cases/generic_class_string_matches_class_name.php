<?php

declare(strict_types=1);

/**
 * @template T = mixed
 */
class GenericClassStringBox
{
    /**
     * @param T $_value
     */
    public function set(mixed $_value): void
    {
    }
}

/**
 * @template T = mixed
 */
final class GenericClassStringOther
{
    /**
     * @param T $_value
     */
    public function set(mixed $_value): void
    {
    }
}

/**
 * @param class-string<GenericClassStringBox> $_class
 */
function generic_class_string_take(string $_class): void
{
}

/**
 * @param class-string<GenericClassStringBox<int>>|class-string<GenericClassStringOther<int>> $class
 */
function generic_class_string_matches_class_name(string $class): void
{
    if ($class === GenericClassStringBox::class) {
        generic_class_string_take($class);
    }
}
