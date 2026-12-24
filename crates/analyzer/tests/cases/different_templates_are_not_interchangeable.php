<?php

declare(strict_types=1);

class DifferentTemplatesBase
{
}

/**
 * @template T of DifferentTemplatesBase
 * @template U of DifferentTemplatesBase
 *
 * @param T $first
 * @param U $second
 *
 * @return T
 */
function different_templates_object(object $first, object $second): object
{
    // @mago-expect analysis:invalid-return-statement
    return $second;
}

/**
 * @template T of DifferentTemplatesBase
 * @template U of DifferentTemplatesBase
 *
 * @param class-string<T> $first
 * @param class-string<U> $second
 *
 * @return class-string<T>
 */
function different_templates_class_string(string $first, string $second): string
{
    // @mago-expect analysis:invalid-return-statement
    return $second;
}

/**
 * @template T of DifferentTemplatesBase
 * @template U of T
 *
 * @param class-string<U> $class
 *
 * @return class-string<T>
 */
function different_templates_bounded_class_string(string $class): string
{
    return $class;
}

/**
 * @template T of DifferentTemplatesBase
 * @template U of T
 *
 * @param U $value
 *
 * @return T
 */
function different_templates_bounded_object(object $value): object
{
    return $value;
}

/**
 * @template T of object
 */
final class DifferentTemplatesBox
{
    /**
     * @param class-string<T> $class
     */
    public function __construct(
        public string $class,
    ) {}

    /**
     * @template U of object
     *
     * @param class-string<U> $class
     */
    public function set(string $class): void
    {
        // @mago-expect analysis:invalid-property-assignment-value
        $this->class = $class;
    }
}
