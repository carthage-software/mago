<?php

declare(strict_types=1);

class StaticConstantPlugin
{
    public const NAME = 'default';

    /**
     * @return static::NAME
     */
    public static function name(): string
    {
        return static::NAME;
    }
}

final class StaticConstantSeo extends StaticConstantPlugin
{
    public const NAME = 'seo';
}

/**
 * @return 'default'
 */
function static_constant_from_class_name(): string
{
    return StaticConstantPlugin::name();
}

/**
 * @return 'default'
 */
function static_constant_from_variable(StaticConstantPlugin $plugin): string
{
    // @mago-expect analysis:invalid-return-statement
    return $plugin::name();
}
