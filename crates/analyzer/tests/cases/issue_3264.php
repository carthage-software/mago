<?php

declare(strict_types=1);

final class Issue3264Unknown extends Exception {}

/**
 * @property string $name
 * @property-read string $sid
 * @property-write string $secret
 */
class Issue3264Resource
{
    /** @throws Issue3264Unknown */
    public function __get(string $name): string
    {
        return $name === 'sid' ? 'abc' : throw new Issue3264Unknown($name);
    }

    /** @throws Issue3264Unknown */
    public function __set(string $name, string $value): void
    {
        if ($name !== 'name') {
            throw new Issue3264Unknown($name . $value);
        }
    }
}

final class Issue3264Child extends Issue3264Resource {}

function issue_3264_documented(Issue3264Resource $resource, Issue3264Child $child): string
{
    $resource->name = 'a';
    $resource->secret = 'b';
    $child->name = 'c';

    return $resource->sid . $resource->name . $child->sid;
}

function issue_3264_undocumented_read(Issue3264Resource $resource): string
{
    return $resource->other; // @mago-expect analysis:unhandled-thrown-type
}

function issue_3264_undocumented_write(Issue3264Resource $resource): void
{
    $resource->other = 'd'; // @mago-expect analysis:unhandled-thrown-type
}
