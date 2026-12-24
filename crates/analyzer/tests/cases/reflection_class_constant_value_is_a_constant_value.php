<?php

declare(strict_types=1);

enum ReflectionClassConstantValueStatus
{
    case Active;
}

/**
 * @return array<array-key, mixed>|scalar|UnitEnum|Closure|null
 *
 * @throws ReflectionException
 */
function reflection_class_constant_value_is_a_constant_value(): array|int|float|string|bool|UnitEnum|Closure|null
{
    return (new ReflectionClassConstant(ReflectionClassConstantValueStatus::class, 'Active'))->getValue();
}
