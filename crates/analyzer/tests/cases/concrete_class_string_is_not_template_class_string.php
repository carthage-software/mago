<?php

declare(strict_types=1);

final class ConcreteClassStringA {}

final class ConcreteClassStringB {}

/**
 * @template T of ConcreteClassStringA|ConcreteClassStringB
 *
 * @param class-string<ConcreteClassStringB> $class
 *
 * @return class-string<T>
 */
function concrete_class_string_is_not_template_class_string(string $class): string
{
    // @mago-expect analysis:invalid-return-statement
    return $class;
}

/**
 * @template T of ConcreteClassStringA|ConcreteClassStringB
 *
 * @return class-string<T>
 */
function literal_class_string_is_not_template_class_string(): string
{
    // @mago-expect analysis:invalid-return-statement
    return ConcreteClassStringB::class;
}

/**
 * @template T of ConcreteClassStringA|ConcreteClassStringB
 *
 * @param class-string<T> $class
 *
 * @return class-string<T>
 */
function narrowed_template_class_string_stays_template(string $class): string
{
    if (is_a($class, ConcreteClassStringB::class, true)) {
        return $class;
    }

    return $class;
}
