<?php

declare(strict_types=1);

final class StaticPropertyNamedLikeVariable
{
    public static ?StaticPropertyNamedLikeVariable $current = null;

    public ?int $value = null;
}

function variable_named_like_static_property_keeps_its_narrowing(): int
{
    if (StaticPropertyNamedLikeVariable::$current === null || StaticPropertyNamedLikeVariable::$current->value === null) {
        return 0;
    }

    $current = new StaticPropertyNamedLikeVariable();
    echo $current->value ?? 0;

    return StaticPropertyNamedLikeVariable::$current->value;
}
