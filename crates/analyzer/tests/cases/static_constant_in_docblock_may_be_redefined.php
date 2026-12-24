<?php

class Plugin
{
    public const string NAME = 'default';
    final public const string FINAL_NAME = 'fixed';

    /** @return static::NAME */
    public function name(): string
    {
        return static::NAME;
    }

    /** @return static::FINAL_NAME */
    public function final_name(): string
    {
        return static::FINAL_NAME;
    }

    /** @param static::NAME $name */
    public function rename(string $name): void
    {
        echo $name;
    }
}

final class Seo extends Plugin
{
    public const string NAME = 'seo';
}

function is_seo(Plugin $plugin): bool
{
    return $plugin->name() === 'seo';
}

function rename_seo(Plugin $plugin): void
{
    $plugin->rename('seo');
}

/** @return 'fixed' */
function final_name(Plugin $plugin): string
{
    return $plugin->final_name();
}

/** @return 'seo' */
function seo_name(Seo $seo): string
{
    return $seo->name();
}
