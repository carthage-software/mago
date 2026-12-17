<?php

declare(strict_types=1);

class ConditionalStaticPlugin
{
    public const NAME = 'default';

    /**
     * @return ($name is static::NAME ? int : string)
     */
    public static function get(string $name): int|string
    {
        return $name === static::NAME ? 1 : '';
    }
}

final class ConditionalStaticSeo extends ConditionalStaticPlugin
{
    public const NAME = 'seo';
}

function conditional_static_non_final(ConditionalStaticPlugin $plugin): int
{
    // @mago-expect analysis:invalid-return-statement
    return $plugin::get('default');
}

function conditional_static_final(ConditionalStaticSeo $seo): int
{
    return $seo::get('seo');
}

function conditional_static_named(): string
{
    return ConditionalStaticSeo::get('default');
}
