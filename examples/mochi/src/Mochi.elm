module Mochi exposing (Model, Msg, init, subscriptions, update, view)

import Game exposing (Dialogue(..), Effect(..), Event(..), Game)
import Html exposing (Html, button, div, h1, p, span, text)
import Html.Attributes exposing (attribute, class, disabled)
import Html.Events exposing (onClick)
import Http
import Json.Decode as Decode
import Pet exposing (Hunger(..), Model(..), Speech(..))
import Quote
import Time


type Countdown
    = Five
    | Four
    | Three
    | Two
    | One


type CountdownStep
    = Waiting Countdown
    | TickNow


type alias Running =
    { game : Game, countdown : Countdown }


{-| Only a living pet has a running clock; a gone pet's game is kept just for display.
-}
type Session
    = Ready
    | Playing Running
    | Over Game


type Msg
    = Start
    | GameEvent Event
    | SecondElapsed


type alias Model =
    { session : Session
    , quoteUrl : String
    }


init : String -> Model
init quoteUrl =
    { session = Ready
    , quoteUrl = quoteUrl
    }


subscriptions : Model -> Sub Msg
subscriptions model =
    case model.session of
        Playing _ ->
            Time.every 1000 (\_ -> SecondElapsed)

        Ready ->
            Sub.none

        Over _ ->
            Sub.none


sessionFor : Game -> Countdown -> Session
sessionFor game countdown =
    case game.pet of
        Gone ->
            Over game

        Egg ->
            Playing { game = game, countdown = countdown }

        Alive _ _ ->
            Playing { game = game, countdown = countdown }


stepCountdown : Countdown -> CountdownStep
stepCountdown countdown =
    case countdown of
        Five ->
            Waiting Four

        Four ->
            Waiting Three

        Three ->
            Waiting Two

        Two ->
            Waiting One

        One ->
            TickNow


secondsText : Countdown -> String
secondsText countdown =
    case countdown of
        Five ->
            "5s"

        Four ->
            "4s"

        Three ->
            "3s"

        Two ->
            "2s"

        One ->
            "1s"


update : Msg -> Model -> ( Model, Cmd Msg )
update msg model =
    case msg of
        Start ->
            ( { model | session = Playing { game = Game.init, countdown = Five } }, Cmd.none )

        GameEvent event ->
            case model.session of
                Playing state ->
                    applyEvent event state model

                Ready ->
                    ( model, Cmd.none )

                Over _ ->
                    ( model, Cmd.none )

        SecondElapsed ->
            case model.session of
                Ready ->
                    ( model, Cmd.none )

                Over _ ->
                    ( model, Cmd.none )

                Playing state ->
                    case stepCountdown state.countdown of
                        Waiting nextCountdown ->
                            ( { model | session = Playing { state | countdown = nextCountdown } }
                            , Cmd.none
                            )

                        TickNow ->
                            applyEvent (Send Pet.Tick) { state | countdown = Five } model


applyEvent : Event -> Running -> Model -> ( Model, Cmd Msg )
applyEvent event state model =
    let
        ( nextGame, effect ) =
            Game.step event state.game
    in
    ( { model | session = sessionFor nextGame state.countdown }
    , case effect of
        None ->
            Cmd.none

        FetchQuote ->
            Http.get
                { url = model.quoteUrl
                , expect = Http.expectJson (Result.toMaybe >> Heard >> GameEvent) (Decode.field "quote" Decode.string)
                }
    )


view : Model -> Html Msg
view model =
    div [ class "pet" ]
        [ p [ class "label" ] [ text "ELM / TLA+" ]
        , h1 [] [ text "Mochi" ]
        , viewScreen model.session
        , viewActions model.session
        , p [ class "hint" ] [ text "One tick every 5 seconds. Feed Mochi." ]
        ]


viewScreen : Session -> Html Msg
viewScreen session =
    let
        ( face, mood, line ) =
            case session of
                Ready ->
                    ( "( · )", "An egg. Waiting for you.", "Press Start to hatch Mochi." )

                Playing { game } ->
                    gameScreen game

                Over game ->
                    gameScreen game

        timerBadge =
            case session of
                Playing { countdown } ->
                    [ span [ class "timer", attribute "role" "timer", attribute "aria-label" "Next tick countdown" ]
                        [ text (secondsText countdown) ]
                    ]

                Ready ->
                    []

                Over _ ->
                    []
    in
    div [ class "screen" ]
        (timerBadge
            ++ [ span [ class "face", attribute "aria-hidden" "true" ] [ text face ]
               , p [ class "mood" ] [ text mood ]
               , p [ class "quote", attribute "aria-live" "polite" ] [ text line ]
               ]
        )


gameScreen : Game -> ( String, String, String )
gameScreen game =
    let
        ( face, mood ) =
            look game.pet
    in
    ( face, mood, quoteLine game )


viewActions : Session -> Html Msg
viewActions session =
    case session of
        Ready ->
            div [ class "actions" ]
                [ button [ onClick Start ] [ text "Start" ] ]

        Over _ ->
            div [ class "actions" ]
                [ button [ onClick Start ] [ text "Hatch again" ] ]

        Playing { game } ->
            viewPlayingActions game.pet


viewPlayingActions : Pet.Model -> Html Msg
viewPlayingActions pet =
    div [ class "actions-stack" ]
        [ div [ class "actions" ]
            [ button [ onClick (GameEvent (Send Pet.Feed)), disabled (not (canFeed pet)) ] [ text "Feed" ]
            , button [ onClick (GameEvent (Send Pet.Talk)), disabled (not (canTalk pet)) ] [ text "Talk" ]
            ]
        , button [ class "restart-btn", onClick Start ] [ text "Restart" ]
        ]


quoteLine : Game -> String
quoteLine game =
    case ( game.pet, game.dialogue ) of
        ( Alive _ Thinking, _ ) ->
            "Looking for a quote…"

        ( Alive _ Quiet, Spoke line ) ->
            Quote.toString line

        ( Alive _ Quiet, LostThought ) ->
            "I lost my thought."

        ( Alive _ Quiet, Silent ) ->
            ""

        ( Egg, _ ) ->
            ""

        ( Gone, _ ) ->
            ""


canFeed : Pet.Model -> Bool
canFeed pet =
    case pet of
        Alive Peckish _ ->
            True

        Alive Starving _ ->
            True

        Alive Full _ ->
            False

        Egg ->
            False

        Gone ->
            False


canTalk : Pet.Model -> Bool
canTalk pet =
    case pet of
        Alive _ Quiet ->
            True

        Alive _ Thinking ->
            False

        Egg ->
            False

        Gone ->
            False


look : Pet.Model -> ( String, String )
look pet =
    case pet of
        Egg ->
            ( "( · )", "An egg. It wobbles." )

        Alive hunger speech ->
            let
                face =
                    case ( hunger, speech ) of
                        ( Starving, _ ) ->
                            "(>﹏<)"

                        ( _, Thinking ) ->
                            "(•_•)"

                        ( Full, Quiet ) ->
                            "(^‿^)"

                        ( Peckish, Quiet ) ->
                            "(•‿•)"

                hungerLabel =
                    case hunger of
                        Full ->
                            "Full"

                        Peckish ->
                            "Peckish"

                        Starving ->
                            "Starving"

                mood =
                    case speech of
                        Quiet ->
                            hungerLabel

                        Thinking ->
                            hungerLabel ++ " · thinking"
            in
            ( face, mood )

        Gone ->
            ( "( . . )", "Gone." )
