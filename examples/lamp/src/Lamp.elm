module Lamp exposing (Model(..), Msg(..), init, update)

import Process
import Task


type Model
    = Dark
    | Lit


type Msg
    = SwitchOn
    | SwitchOff


init : Model
init =
    Dark


update : Msg -> Model -> ( Model, Cmd Msg )
update msg _ =
    case msg of
        SwitchOn ->
            ( Lit
            , Process.sleep 1000
                |> Task.perform (always SwitchOff)
            )

        SwitchOff ->
            ( Dark
            , Cmd.none
            )
