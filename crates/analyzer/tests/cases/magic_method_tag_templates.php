<?php

declare(strict_types=1);

/**
 * @method T identity<T>(T $value)
 * @method static list<U> many<U of int>(U $value)
 */
final class MagicMethodTagTemplates
{
    /**
     * @param list<mixed> $arguments
     */
    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }

    /**
     * @param list<mixed> $arguments
     */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return null;
    }
}

function magic_method_tag_templates(MagicMethodTagTemplates $magic): string
{
    $many = MagicMethodTagTemplates::many(3);

    return $magic->identity('value') . count($many);
}
