<?php

declare(strict_types=1);

final class Issue2940Name
{
    public null|string $db = null;
}

final class Issue2940Stmt
{
    public null|Issue2940Name $name = null;
}

function issue2940Empty(Issue2940Stmt $s): void
{
    if (!empty($s->name->db)) {
        echo $s->name->db;
    }

    // @mago-expect analysis:possibly-null-property-access
    echo $s->name->db;
}

function issue2940Isset(Issue2940Stmt $s): void
{
    if (isset($s->name->db)) {
        echo $s->name->db;
    }

    // @mago-expect analysis:possibly-null-property-access
    echo $s->name->db;
}

function issue2940Coalesce(Issue2940Stmt $s): string
{
    if (!empty($s->name->db)) {
        echo $s->name->db;
    }

    return $s->name->db ?? '';
}

function issue2940ElseBranch(Issue2940Stmt $s): void
{
    if (!empty($s->name->db)) {
        echo $s->name->db;
    } else {
        // @mago-expect analysis:possibly-null-property-access
        echo $s->name->db;
    }
}

function issue2940ReadTwice(Issue2940Stmt $s): void
{
    // @mago-expect analysis:possibly-null-property-access
    echo $s->name->db;
    echo $s->name->db;
}
