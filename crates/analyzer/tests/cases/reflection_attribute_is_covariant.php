<?php

#[Attribute(Attribute::TARGET_CLASS)]
final class Route
{
}

#[Route]
final class HomeController
{
}

/** @param ReflectionAttribute<object> $attribute */
function attribute_name(ReflectionAttribute $attribute): string
{
    return $attribute->getName();
}

/** @param list<ReflectionAttribute<object>> $attributes */
function attribute_count(array $attributes): int
{
    return count($attributes);
}

/** @param ReflectionAttribute<Override> $attribute */
function override_name(ReflectionAttribute $attribute): string
{
    return $attribute->getName();
}

/** @param ReflectionAttribute<object> $attribute */
function wider(ReflectionAttribute $attribute): string
{
    // @mago-expect analysis:less-specific-argument
    return override_name($attribute);
}

/** @throws ReflectionException */
function routes(): int
{
    $class = new ReflectionClass(HomeController::class);
    foreach ($class->getAttributes(Route::class) as $attribute) {
        echo attribute_name($attribute);
    }

    return attribute_count($class->getAttributes(Route::class));
}
