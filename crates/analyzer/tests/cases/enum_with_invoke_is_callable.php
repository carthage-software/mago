<?php

declare(strict_types=1);

interface InvokableEnumNamed {}

enum InvokableEnumOperation implements InvokableEnumNamed
{
    case Increment;

    public function __invoke(int $value): int
    {
        return $value + 1;
    }
}

/** @param callable(int): int $operation */
function invokable_enum_apply(callable $operation, int $value): int
{
    return $operation($value);
}

function invokable_enum_direct(InvokableEnumOperation $operation): int
{
    return $operation(1);
}

function invokable_enum_guarded(InvokableEnumOperation|int $operation): int
{
    if (is_callable($operation)) {
        return $operation(1);
    }

    return 0;
}

/** @param InvokableEnumNamed&InvokableEnumOperation $operation */
function invokable_enum_intersection($operation): int
{
    return $operation(1);
}

echo invokable_enum_apply(InvokableEnumOperation::Increment, 1);
echo (InvokableEnumOperation::Increment)(1);
