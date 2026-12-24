<?php

declare(strict_types=1);

/**
 * @param list<Socket> $sockets
 */
function socket_select_take_list(array $sockets): void
{
    echo count($sockets);
}

/**
 * @param array<string, Socket> $sockets
 */
function socket_select_take_named(array $sockets): void
{
    echo count($sockets);
}

/**
 * @param array<string, Socket> $read
 */
function socket_select_keeps_its_arrays(Socket $peer, array $read): void
{
    $ready = [$peer];
    $write = [];
    $except = null;
    socket_select($ready, $write, $except, 2);

    socket_select_take_list($write);
    echo count($ready);

    $none = null;
    socket_select($read, $none, $except, 2);
    socket_select_take_named($read);
}
