<?php

function a($entity, $manager)
{
    return (
        $entity->getEntityTypeId() !== 'menu_link_content'
        && $manager->isEntityTypeEnabled('menu_link_content', 'en')
    );
}

function b($entity, $manager)
{
    return (
        $manager->isEntityTypeEnabled('menu_link_content', 'en')
        && $entity->getEntityTypeId() !== 'menu_link_content'
    );
}

function c($entity)
{
    return (
        $entity
        + ['key' => 'value', 'another_key' => 'another value', 'third_key' => 'third value', 'fourth_key' => 'x']
    );
}

function d($entity)
{
    return $entity === [
        'key' => 'value',
        'another_key' => 'another value',
        'third_key' => 'third value',
        'fourth_key' => 'x',
    ];
}

function e($entity, $manager)
{
    return (
        $entity
        && $manager->all(function ($item) {
            return $item;
        })
    );
}

function f($entity, $manager)
{
    return $entity ?? $manager->isEntityTypeEnabled(
        'menu_link_content',
        'menu_link_content',
        'menu_link_content',
        'en',
    );
}

function g($entity, $manager)
{
    return (
        $entity
        . new VeryLongClassNameForTheTestCase('menu_link_content', 'menu_link_content', 'menu_link_content', 'en')
    );
}

function h($entity, $manager)
{
    return $entity && $manager->isEntityTypeEnabled('menu_link_content', 'en');
}

$callback = fn($entity) => (
    $entity->getEntityTypeId() !== 'menu_link_content'
    && $manager->isEntityTypeEnabled('menu_link', 'en')
);
