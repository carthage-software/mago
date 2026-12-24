<?php

declare(strict_types=1);

/**
 * @template T of object
 */
class StaticOfStaticMethodBox
{
    /**
     * @param T $value
     */
    final public function __construct(
        public object $value,
    ) {}

    /**
     * @return static
     */
    public static function make(): static
    {
        return new static(new stdClass());
    }

    /**
     * @return static
     */
    public function same(): static
    {
        return $this;
    }
}

/**
 * @param StaticOfStaticMethodBox<DateTime> $box
 */
function static_of_static_method_through_object(StaticOfStaticMethodBox $box): string
{
    // @mago-expect analysis:ambiguous-object-method-access,mixed-return-statement
    return $box->make()->value->format('Y');
}

/**
 * @param class-string<StaticOfStaticMethodBox<DateTime>> $class
 */
function static_of_static_method_through_class_string(string $class): string
{
    // @mago-expect analysis:ambiguous-object-method-access,mixed-return-statement
    return $class::make()->value->format('Y');
}

/**
 * @param StaticOfStaticMethodBox<DateTime> $box
 */
function static_of_instance_method_keeps_type_arguments(StaticOfStaticMethodBox $box): string
{
    return $box->same()->value->format('Y');
}
